use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowState {
    Configured,
    Created,
    Active,
    Paused,
    Terminated,
    Expired,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowAction {
    Create,
    Activate,
    Pause,
    Resume,
    Terminate,
}

impl WorkflowState {
    pub fn permits_dispatch(self) -> bool {
        self == Self::Active
    }

    pub fn allows_expiry(self) -> bool {
        !matches!(self, Self::Terminated | Self::Expired)
    }

    pub fn apply(self, action: WorkflowAction) -> Option<Self> {
        match (self, action) {
            (Self::Configured, WorkflowAction::Create) => Some(Self::Created),
            (Self::Created, WorkflowAction::Activate) | (Self::Paused, WorkflowAction::Resume) => {
                Some(Self::Active)
            }
            (Self::Active, WorkflowAction::Pause) => Some(Self::Paused),
            (Self::Created | Self::Active | Self::Paused, WorkflowAction::Terminate) => {
                Some(Self::Terminated)
            }
            _ => None,
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match next {
            Self::Expired => self.allows_expiry(),
            Self::Configured => false,
            Self::Created => self.apply(WorkflowAction::Create) == Some(next),
            Self::Active => {
                self.apply(WorkflowAction::Activate) == Some(next)
                    || self.apply(WorkflowAction::Resume) == Some(next)
            }
            Self::Paused => self.apply(WorkflowAction::Pause) == Some(next),
            Self::Terminated => self.apply(WorkflowAction::Terminate) == Some(next),
        }
    }
}
