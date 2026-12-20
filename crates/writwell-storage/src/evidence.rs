use crate::{
    Context, StorageError,
    files::{create_private_file, open_private},
    session::State,
    workflow::Workflow,
};
use rusqlite::{Connection, Transaction, params};
use std::{
    io::{self, Read},
    path::Path,
};
use writwell_core::Timestamp;
use writwell_evidence::{
    Activation, Bundle, Bytes, Capture, Chain, Checkpoint, Context as EvidenceContext, Event, Head,
    MAX_RECEIPT_BYTES, MAX_RECEIPTS, Receipt, SEMANTICS_VERSION, Signer, TrustedKey, canonical,
    decode,
};
use zeroize::Zeroizing;

const KEY_FILE: &str = ".writwell-signing-key";

pub(crate) struct Journal {
    pub(crate) id: Bytes<32>,
    context: EvidenceContext,
    signer: Signer,
    pub(crate) capture: Capture,
}

impl Journal {
    pub(crate) fn initialize(
        db_path: &Path,
        context: &Context,
        capture: Capture,
        resume_migration: bool,
    ) -> Result<Self, StorageError> {
        let key_path = db_path.with_file_name(KEY_FILE);
        let signer = match key_path.symlink_metadata() {
            Ok(_) if resume_migration => read_key(db_path)?,
            Ok(_) => return Err(StorageError::State),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let mut seed = Zeroizing::new([0; 32]);
                getrandom::fill(seed.as_mut()).map_err(|_| StorageError::Signing)?;
                create_private_file(&key_path, seed.as_ref())?;
                Signer::from_seed(&seed)
            }
            Err(error) => return Err(error.into()),
        };
        let mut id = [0; 32];
        getrandom::fill(&mut id).map_err(|_| StorageError::Signing)?;
        Ok(Self {
            id: Bytes(id),
            context: evidence_context(context)?,
            signer,
            capture,
        })
    }

    pub(crate) fn activate(
        &self,
        tx: &Transaction<'_>,
        state: &State,
        activation: Activation,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        let chain = Chain::new(self.id, self.context.clone(), self.signer.public())?;
        tx.execute(
            "INSERT INTO evidence_head VALUES(1,?1,?2,?3,0,?4)",
            params![
                self.id.0.as_slice(),
                self.signer.public().key_id.0.as_slice(),
                self.capture == Capture::AuthorizationMetadata,
                chain.head().commitment.0.as_slice()
            ],
        )?;
        let state = state.evidence()?;
        self.append(
            tx,
            at,
            Event::Activation {
                activation,
                capture: self.capture,
                state,
            },
        )
    }

    pub(crate) fn load(
        db_path: &Path,
        connection: &Connection,
        context: &Context,
        state: &State,
    ) -> Result<Self, StorageError> {
        let (id, key, capture): (Vec<u8>, Vec<u8>, bool) = connection.query_row(
            "SELECT chain,key_id,capture FROM evidence_head WHERE singleton=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let signer = read_key(db_path)?;
        if signer.public().key_id.0.as_slice() != key {
            return Err(StorageError::Signing);
        }
        let journal = Self {
            id: bytes(id)?,
            context: evidence_context(context)?,
            signer,
            capture: if capture {
                Capture::AuthorizationMetadata
            } else {
                Capture::EvidenceOnly
            },
        };
        let (chain, receipts) = journal.read_chain(connection)?;
        let registry = crate::management::load(connection)?;
        if chain.is_managed() != registry.is_some() || chain.management() != registry.as_ref() {
            return Err(StorageError::Corrupt);
        }
        if chain.contexts() != crate::contexts::load(connection)?.as_ref() {
            return Err(StorageError::Corrupt);
        }
        let workflow = Workflow::load(connection)?;
        if chain.is_workflow() != workflow.is_some()
            || chain.workflow() != workflow.as_ref().map(Workflow::witness).transpose()?
        {
            return Err(StorageError::Corrupt);
        }
        crate::audit::verify(connection, state, &receipts)?;
        Ok(journal)
    }

    pub(crate) fn append(
        &self,
        tx: &Transaction<'_>,
        at: Timestamp,
        event: Event,
    ) -> Result<(), StorageError> {
        let head = read_head(tx)?;
        if head.sequence >= MAX_RECEIPTS as u64 {
            return Err(StorageError::Limits);
        }
        let receipt = self
            .signer
            .extend(self.id, &self.context, head, at, event)?;
        let sequence = i64::try_from(receipt.body.sequence).map_err(|_| StorageError::Limits)?;
        let commitment = receipt.commitment()?;
        tx.execute(
            "INSERT INTO evidence_receipts VALUES (?1,?2)",
            params![sequence, canonical(&receipt)?],
        )
        .map_err(|_| StorageError::EvidencePersistence)?;
        let changed = tx
            .execute(
                "UPDATE evidence_head SET sequence=?1,commitment=?2
               WHERE singleton=1 AND sequence=?3 AND commitment=?4",
                params![
                    sequence,
                    commitment.0.as_slice(),
                    sequence - 1,
                    head.commitment.0.as_slice()
                ],
            )
            .map_err(|_| StorageError::EvidencePersistence)?;
        crate::request::change_one(changed).map_err(|_| StorageError::EvidencePersistence)
    }

    pub(crate) fn public(&self) -> TrustedKey {
        self.signer.public()
    }

    pub(crate) fn bundle(&self, connection: &Connection) -> Result<Bundle, StorageError> {
        let (_, receipts) = self.read_chain(connection)?;
        Ok(Bundle::from_receipts(self.public(), receipts)?)
    }

    pub(crate) fn checkpoint(
        &self,
        connection: &Connection,
        at: Timestamp,
    ) -> Result<Checkpoint, StorageError> {
        let (chain, _) = self.read_chain(connection)?;
        Ok(self.signer.checkpoint(&chain, at)?)
    }

    pub(crate) fn head_checkpoint(
        &self,
        connection: &Connection,
        at: Timestamp,
    ) -> Result<Checkpoint, StorageError> {
        let head = read_head(connection)?;
        let bytes: Vec<u8> = connection.query_row(
            "SELECT receipt FROM evidence_receipts WHERE sequence=?1",
            [i64::try_from(head.sequence).map_err(|_| StorageError::Corrupt)?],
            |row| row.get(0),
        )?;
        let receipt: Receipt = decode(&bytes, MAX_RECEIPT_BYTES, 150)?;
        if receipt.body.sequence != head.sequence
            || receipt.commitment()? != head.commitment
            || receipt.body.chain != self.id
            || receipt.body.context != self.context
            || receipt.body.at > at
        {
            return Err(StorageError::Corrupt);
        }
        Ok(self.signer.checkpoint_head(self.id, head, at)?)
    }

    fn read_chain(&self, connection: &Connection) -> Result<(Chain, Vec<Receipt>), StorageError> {
        let head = read_head(connection)?;
        let mut chain = Chain::new(self.id, self.context.clone(), self.public())?;
        let mut receipts = Vec::new();
        let mut query = connection
            .prepare("SELECT sequence,receipt FROM evidence_receipts ORDER BY sequence")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let sequence: u32 = row.get(0)?;
            let data: Vec<u8> = row.get(1)?;
            let receipt: Receipt = decode(&data, MAX_RECEIPT_BYTES, 150)?;
            if receipt.body.sequence != u64::from(sequence) {
                return Err(StorageError::Corrupt);
            }
            if let Event::Activation { capture, .. } = &receipt.event
                && *capture != self.capture
            {
                return Err(StorageError::Corrupt);
            }
            chain.accept(&receipt)?;
            receipts.push(receipt);
        }
        if receipts.is_empty() || chain.head() != head {
            return Err(StorageError::Corrupt);
        }
        Ok((chain, receipts))
    }
}

pub(crate) fn read_head(connection: &Connection) -> Result<Head, StorageError> {
    let (sequence, commitment): (u32, Vec<u8>) = connection.query_row(
        "SELECT sequence,commitment FROM evidence_head WHERE singleton=1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(Head {
        sequence: u64::from(sequence),
        commitment: bytes(commitment)?,
    })
}

fn evidence_context(context: &Context) -> Result<EvidenceContext, StorageError> {
    Ok(EvidenceContext {
        session: context.session.clone(),
        contract: context.contract.digest().to_string().parse()?,
        configuration: Bytes(context.configuration),
        semantics: SEMANTICS_VERSION,
    })
}

fn read_key(db_path: &Path) -> Result<Signer, StorageError> {
    let mut file =
        open_private(&db_path.with_file_name(KEY_FILE)).map_err(|_| StorageError::Signing)?;
    let mut seed = Zeroizing::new([0; 32]);
    file.read_exact(seed.as_mut())
        .map_err(|_| StorageError::Signing)?;
    let mut extra = Zeroizing::new([0]);
    if file
        .read(extra.as_mut())
        .map_err(|_| StorageError::Signing)?
        != 0
    {
        return Err(StorageError::Signing);
    }
    Ok(Signer::from_seed(&seed))
}

pub(crate) fn bytes(value: Vec<u8>) -> Result<Bytes<32>, StorageError> {
    Ok(Bytes(value.try_into().map_err(|_| StorageError::Corrupt)?))
}
