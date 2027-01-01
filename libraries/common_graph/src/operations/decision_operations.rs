use std::error::Error;

use bezotcorp_site_common::{CalendarDate, Timestamp};
use serde_json::Value;

use crate::operations::AdministrativeAct;
use crate::{EdgeId, GraphDocument, NodeId, Transaction, TypeqlLiteral};

/// History of the administrative decisions of an organization.
pub struct DecisionOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> DecisionOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    /// Records a decision about `subject`, the instance of `subject_type`
    /// carrying that graph identifier.
    pub(crate) async fn record(
        &self,
        act: &AdministrativeAct,
        kind: &str,
        subject_type: &str,
        subject: &TypeqlLiteral,
    ) -> Result<(), Box<dyn Error>> {
        self.record_with_dates(act, kind, subject_type, subject, None)
            .await
    }

    pub(crate) async fn record_dated(
        &self,
        act: &AdministrativeAct,
        kind: &str,
        subject_type: &str,
        subject: &TypeqlLiteral,
        date: &CalendarDate,
        previous: Option<&CalendarDate>,
    ) -> Result<(), Box<dyn Error>> {
        self.record_with_dates(act, kind, subject_type, subject, Some((date, previous)))
            .await
    }

    async fn record_with_dates(
        &self,
        act: &AdministrativeAct,
        kind: &str,
        subject_type: &str,
        subject: &TypeqlLiteral,
        dates: Option<(&CalendarDate, Option<&CalendarDate>)>,
    ) -> Result<(), Box<dyn Error>> {
        let dates = match dates {
            Some((date, previous)) => {
                let mut attributes = format!(", has decision-date {}", TypeqlLiteral::date(date));
                if let Some(previous) = previous {
                    attributes.push_str(&format!(
                        ", has previous-decision-date {}",
                        TypeqlLiteral::date(previous)
                    ));
                }
                attributes
            }
            None => String::new(),
        };
        let id = TypeqlLiteral::edge(EdgeId::new());
        let now = TypeqlLiteral::datetime(Timestamp::now());
        let kind = TypeqlLiteral::string(kind)?;
        let reason = TypeqlLiteral::string(act.reason())?;
        let organization = TypeqlLiteral::node(act.organization());

        let (author_match, author_role) = match act.author() {
            Some(author) => (
                format!(
                    "$author isa collaborator, has graph-id {};",
                    TypeqlLiteral::node(author),
                ),
                ", author: $author",
            ),
            None => (String::new(), ""),
        };

        self.transaction
            .write_once(
                &format!(
                    "match $organization isa organization, has graph-id {organization}; \
                     $subject isa {subject_type}, has graph-id {subject}; {author_match} \
                     insert $decision isa administrative-decision, \
                     links (organization: $organization, subject: $subject{author_role}), \
                     has graph-id {id}, has created-at {now}, \
                     has decision-kind {kind}, has decision-reason {reason}{dates};"
                ),
                "Unknown decision participant",
            )
            .await
    }

    /// Written in the same transaction as the administrative operation.
    pub async fn confirm(&self, organization: NodeId, id: EdgeId) -> Result<(), Box<dyn Error>> {
        let organization = TypeqlLiteral::node(organization);
        let id = TypeqlLiteral::edge(id);
        let now = TypeqlLiteral::datetime(Timestamp::now());

        self.transaction
            .write_once(
                &format!(
                    "match $org isa organization, has graph-id {organization}; \
                     insert $receipt isa administrative-receipt, \
                     links (organization: $org), has graph-id {id}, has created-at {now};"
                ),
                "Unknown administrative receipt organization",
            )
            .await
    }

    pub async fn confirmed(
        &self,
        organization: NodeId,
        id: EdgeId,
    ) -> Result<bool, Box<dyn Error>> {
        let organization = TypeqlLiteral::node(organization);
        let id = TypeqlLiteral::edge(id);

        Ok(!self
            .transaction
            .documents(&format!(
                "match $org isa organization, has graph-id {organization}; \
             $receipt isa administrative-receipt, links (organization: $org), \
             has graph-id {id}; fetch {{ \"id\": $receipt.graph-id }};"
            ))
            .await?
            .is_empty())
    }

    pub async fn history(&self, organization: NodeId) -> Result<Vec<Value>, Box<dyn Error>> {
        let organization = TypeqlLiteral::node(organization);

        let documents = self
            .transaction
            .documents(&format!(
                "match $organization isa organization, has graph-id {organization}; \
                 $decision isa administrative-decision, \
                 links (organization: $organization, subject: $subject), \
                 has created-at $created; \
                 $subject has graph-id $subject-id; \
                 try {{ $decision links (author: $author); \
                 $author has collaborator-key $author-key; }}; \
                 sort $created; \
                 fetch {{ \"id\": $decision.graph-id, \"created_at\": $created, \
                 \"kind\": $decision.decision-kind, \"reason\": $decision.decision-reason, \
                 \"effective_date\": $decision.decision-date, \"previous_effective_date\": $decision.previous-decision-date, \
                 \"subject_id\": $subject-id, \"author\": $author-key }};"
            ))
            .await?;

        Ok(documents
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }
}
