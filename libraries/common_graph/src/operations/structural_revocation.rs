use std::{error::Error, io};

use bezotcorp_site_common::CalendarDate;

use crate::operations::{AdministrativeAct, DecisionOperations};
use crate::{EdgeId, Transaction, TypeqlLiteral};

/// A structural relationship is never deleted. An already recorded
/// revocation can only be advanced, preserving both dates in the audit.
pub(crate) struct StructuralRevocation;

impl StructuralRevocation {
    pub(crate) async fn apply(
        transaction: &Transaction,
        act: &AdministrativeAct,
        relation: &str,
        id: EdgeId,
        scope: &str,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        let identifier = TypeqlLiteral::edge(id);
        let effective = TypeqlLiteral::date(date);
        let reason = TypeqlLiteral::string(act.reason())?;
        let missing = || {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Unknown or already closed structural relationship",
            )
        };
        let matching = format!(
            "$record isa {relation}, has graph-id {identifier}, has exclusive-key $key; {scope} \
             $record has created-at $created; $created <= {effective}T23:59:59.999999999+00:00;"
        );
        let records = transaction
            .documents(&format!(
                "match {matching} fetch {{ \"revoked_at\": $record.revoked-at }};"
            ))
            .await?;
        let [record] = records.as_slice() else {
            return Err(missing().into());
        };
        let previous = record.optional_date("revoked_at")?;
        let update = match &previous {
            Some(previous) if previous > date => {
                let previous = TypeqlLiteral::date(previous);
                format!(
                    "$record has revoked-at $previous, has revocation-reason $old-reason; \
                     $previous == {previous}; \
                     delete has $previous of $record; has $old-reason of $record; \
                     insert $record has revoked-at {effective}, has revocation-reason {reason};"
                )
            }
            Some(_) => return Err(missing().into()),
            None => {
                let closed = TypeqlLiteral::string(&format!("closed/{id}"))?;
                format!(
                    "not {{ $record has revoked-at $previous; }}; \
                     delete has $key of $record; \
                     insert $record has exclusive-key {closed}, has revoked-at {effective}, has revocation-reason {reason};"
                )
            }
        };

        transaction
            .write_once(
                &format!("match {matching} {update}"),
                "Structural relationship changed or is already closed",
            )
            .await?;
        DecisionOperations::new(transaction)
            .record_dated(
                act,
                "detach",
                relation,
                &identifier,
                date,
                previous.as_ref(),
            )
            .await
    }
}
