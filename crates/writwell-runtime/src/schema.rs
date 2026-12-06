use crate::config::BindingConfig;
use jsonschema::Validator;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use writwell_core::{
    ContractDigest, DataFlow, Request, RequestId, ResourceLabel, Selector, ServerId,
};
use writwell_mcp::Object;

const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SchemaError {
    Invalid,
    Unsupported,
    FingerprintMismatch,
    ResourceMapping,
}

pub(crate) fn fingerprint(server: &ServerId, definition: &Object) -> Result<String, SchemaError> {
    let mut enrolled = json!({
        "server": server,
        "name": definition.get("name").ok_or(SchemaError::Invalid)?,
        "inputSchema": definition.get("inputSchema").ok_or(SchemaError::Invalid)?,
        "outputSchema": definition.get("outputSchema"),
    });
    enrolled.sort_all_objects();
    let mut digest = Sha256::new();
    digest.update(b"writwell.mcp-tool-schema.v1\0");
    digest.update(serde_json::to_vec(&enrolled).map_err(|_| SchemaError::Invalid)?);
    Ok(ContractDigest::from_bytes(digest.finalize().into()).to_string())
}

struct Offline;

impl jsonschema::Retrieve for Offline {
    fn retrieve(
        &self,
        _: &jsonschema::Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Err("external schema retrieval disabled".into())
    }
}

fn check_subset(schema: &Value, depth: usize) -> Result<(), SchemaError> {
    if depth > 8 {
        return Err(SchemaError::Unsupported);
    }
    let fields = schema.as_object().ok_or(SchemaError::Unsupported)?;
    for (key, value) in fields {
        match key.as_str() {
            "$schema" if depth == 1 && value == DIALECT => {}
            "type"
                if value.as_str().is_some_and(|kind| {
                    matches!(
                        kind,
                        "object" | "array" | "string" | "boolean" | "number" | "integer" | "null"
                    )
                }) => {}
            "properties" => {
                for child in value.as_object().ok_or(SchemaError::Invalid)?.values() {
                    check_subset(child, depth + 1)?;
                }
            }
            "items" => check_subset(value, depth + 1)?,
            "additionalProperties" if value == false => {}
            "required" | "enum" | "const" | "minLength" | "maxLength" | "minItems" | "maxItems"
            | "minimum" | "maximum" | "title" | "description" | "default" => {}
            _ => return Err(SchemaError::Unsupported),
        }
    }
    Ok(())
}

fn validator(schema: &Value) -> Result<Validator, SchemaError> {
    check_subset(schema, 1)?;
    jsonschema::draft202012::options()
        .with_retriever(Offline)
        .build(schema)
        .map_err(|_| SchemaError::Invalid)
}

#[derive(Serialize)]
pub(crate) struct Candidate {
    pub(crate) server: ServerId,
    pub(crate) tool: String,
    pub(crate) fingerprint: String,
    #[serde(rename = "inputSchema")]
    pub(crate) input_schema: Value,
    #[serde(rename = "outputSchema", skip_serializing_if = "Option::is_none")]
    pub(crate) output_schema: Option<Value>,
}

impl Candidate {
    pub(crate) fn from_tool(
        server: &ServerId,
        mut definition: Object,
    ) -> Result<Self, SchemaError> {
        let fingerprint = fingerprint(server, &definition)?;
        Ok(Self {
            server: server.clone(),
            tool: definition
                .remove("name")
                .and_then(|value| value.as_str().map(str::to_owned))
                .ok_or(SchemaError::Invalid)?,
            fingerprint,
            input_schema: definition
                .remove("inputSchema")
                .ok_or(SchemaError::Invalid)?,
            output_schema: definition.remove("outputSchema"),
        })
    }
}

pub(crate) struct BoundTool {
    pub(crate) configured: BindingConfig,
    pub(crate) generation: u64,
    input: Validator,
    output: Option<Validator>,
    argument_names: BTreeSet<String>,
    pub(crate) listed: Value,
}

pub(crate) struct CheckedCall {
    pub(crate) request: Request,
    pub(crate) generation: u64,
    pub(crate) fingerprint: String,
    pub(crate) arguments: Value,
}

impl BoundTool {
    pub(crate) fn new(
        configured: BindingConfig,
        candidate: Candidate,
        generation: u64,
    ) -> Result<Self, SchemaError> {
        if candidate.fingerprint != configured.fingerprint {
            return Err(SchemaError::FingerprintMismatch);
        }

        let schema = &candidate.input_schema;
        let properties = schema
            .get("properties")
            .and_then(Value::as_object)
            .ok_or(SchemaError::ResourceMapping)?;
        let resource_field = &configured.resource_argument;
        let is_string_resource = properties
            .get(resource_field)
            .and_then(|value| value.get("type"))
            .is_some_and(|kind| kind == "string");
        let is_required = schema
            .get("required")
            .and_then(Value::as_array)
            .is_some_and(|required| {
                required
                    .iter()
                    .any(|field| field == resource_field.as_str())
            });
        if schema.get("type") != Some(&json!("object")) || !is_string_resource || !is_required {
            return Err(SchemaError::ResourceMapping);
        }
        let input = validator(schema)?;
        let output = candidate
            .output_schema
            .as_ref()
            .map(validator)
            .transpose()?;
        let argument_names = properties.keys().cloned().collect();
        let mut listed = json!({"name": configured.name, "inputSchema": candidate.input_schema});
        if let Some(output) = candidate.output_schema {
            listed["outputSchema"] = output;
        }
        Ok(Self {
            configured,
            generation,
            input,
            output,
            argument_names,
            listed,
        })
    }

    pub(crate) fn check(&self, id: RequestId, arguments: Object) -> Option<CheckedCall> {
        if arguments
            .keys()
            .any(|key| !self.argument_names.contains(key))
        {
            return None;
        }
        let arguments = Value::Object(arguments);
        if !self.input.is_valid(&arguments) {
            return None;
        }
        let resource: ResourceLabel = arguments
            .get(&self.configured.resource_argument)?
            .as_str()?
            .parse()
            .ok()?;
        let request = Request {
            id,
            selector: Selector {
                server: self.configured.server.clone(),
                tool: self.configured.tool.clone(),
                action: self.configured.action.clone(),
                resource,
            },
            flow: DataFlow::from(&self.configured.flow),
        };
        Some(CheckedCall {
            request,
            generation: self.generation,
            fingerprint: self.configured.fingerprint.clone(),
            arguments,
        })
    }

    pub(crate) fn checked_result(&self, mut upstream: Object) -> Option<Object> {
        let error = match upstream.remove("isError") {
            Some(Value::Bool(value)) => value,
            None => false,
            _ => return None,
        };
        let Value::Array(content) = upstream.remove("content")? else {
            return None;
        };
        let mut text_content = Vec::with_capacity(content.len());
        for item in content {
            let text = item.get("text")?.as_str()?;
            if item.get("type") != Some(&json!("text")) {
                return None;
            }
            text_content.push(json!({"type": "text", "text": text}));
        }
        if error {
            return Some(Object::from_iter([
                ("isError".into(), json!(true)),
                (
                    "content".into(),
                    json!([{"type": "text", "text": "Upstream tool reported an error"}]),
                ),
            ]));
        }
        let structured = upstream.remove("structuredContent");
        if let Some(validator) = &self.output
            && !structured
                .as_ref()
                .is_some_and(|value| validator.is_valid(value))
        {
            return None;
        }
        let mut outcome = Object::from_iter([
            ("isError".into(), json!(false)),
            ("content".into(), json!(text_content)),
        ]);
        if let Some(structured) = structured {
            outcome.insert("structuredContent".into(), structured);
        }
        Some(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Flow;
    use writwell_core::Classification;

    fn candidate(schema: Value) -> Candidate {
        let definition = json!({"name": "write_file", "inputSchema": schema});
        Candidate::from_tool(
            &"files".parse().unwrap(),
            definition.as_object().unwrap().clone(),
        )
        .unwrap()
    }

    #[test]
    fn fingerprint_binds_server_and_schema_and_ignores_map_order() {
        let first = candidate(
            json!({"type":"object","required":["path"],"properties":{"path":{"type":"string"}}}),
        );
        let same = candidate(
            json!({"properties":{"path":{"type":"string"}},"required":["path"],"type":"object"}),
        );
        let changed = candidate(
            json!({"type":"object","required":["path"],"properties":{"path":{"type":"string","maxLength":30}}}),
        );
        assert_eq!(first.fingerprint, same.fingerprint);
        assert_ne!(first.fingerprint, changed.fingerprint);
        let definition = json!({"name": first.tool, "inputSchema": first.input_schema});
        assert_ne!(
            first.fingerprint,
            fingerprint(&"other".parse().unwrap(), definition.as_object().unwrap()).unwrap()
        );
    }

    #[test]
    fn refuses_unimplemented_constraints_and_external_references() {
        for schema in [
            json!({"$ref":"https://example.invalid/untrusted"}),
            json!({"type":"object","properties":{"path":{"pattern":".+"}}}),
            json!({"type":"array","items":{"$ref":"file:///irrelevant"}}),
            json!({"$schema":"https://json-schema.org/draft-07/schema"}),
        ] {
            assert!(matches!(validator(&schema), Err(SchemaError::Unsupported)));
        }
    }

    #[test]
    fn a_binding_only_uses_its_own_validated_arguments_and_pinned_identity() {
        let candidate = candidate(
            json!({"type":"object","required":["path"],"properties":{"path":{"type":"string"}}}),
        );
        let binding = BindingConfig {
            name: "write_note".into(),
            server: "files".parse().unwrap(),
            tool: "write_file".parse().unwrap(),
            action: "write".parse().unwrap(),
            resource_argument: "path".into(),
            flow: Flow::Local {
                classification: Classification::Public,
            },
            fingerprint: candidate.fingerprint.clone(),
        };
        let bound = BoundTool::new(binding, candidate, 2).unwrap();
        for arguments in [
            json!({}),
            json!({"path":5}),
            json!({"path":"../x"}),
            json!({"path":"ok","server":"other"}),
        ] {
            assert!(
                bound
                    .check(
                        "probe".parse().unwrap(),
                        arguments.as_object().unwrap().clone()
                    )
                    .is_none()
            );
        }
        let arguments = json!({"path":"notes/allowed.txt"});
        let checked = bound
            .check(
                "valid".parse().unwrap(),
                arguments.as_object().unwrap().clone(),
            )
            .unwrap();
        assert_eq!(checked.arguments, arguments);
        assert_eq!(checked.request.selector.server.to_string(), "files");
        assert_eq!(
            checked.request.selector.resource.to_string(),
            "notes/allowed.txt"
        );
        assert_eq!(checked.generation, 2);
        assert_eq!(checked.fingerprint, bound.configured.fingerprint);
    }
}
