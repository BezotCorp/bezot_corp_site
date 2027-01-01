use crate::collaborators::Mission;

pub(crate) enum MissionStart {
    Submitted(String),
    Active(Box<Mission>),
}
