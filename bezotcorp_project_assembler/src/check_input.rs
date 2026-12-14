use crate::{
    content_reader::ContentModel, dist_snapshot::DistSnapshot, output_invariants::OutputInvariants,
};

/// Everything an output check may look at.
pub(crate) struct CheckInput<'a> {
    pub(crate) dist: &'a DistSnapshot,
    pub(crate) invariants: &'a OutputInvariants,
    pub(crate) content: &'a ContentModel,
}
