use std::{collections::BTreeMap, io};

use bezotcorp_common_graph::NodeId;
use bezotcorp_site_common::{invalid_data, new_uuid};

use crate::direct_contact::{private_record_store::PrivateRecordStore, storage::Storage};

type Stamps = [Option<u64>; 2];

/// Technical delivery state, independent of the individual's reading receipts.
/// Only the authenticated actor's scheduler receives its opaque wake ticket.
pub(crate) struct NotificationDelivery {
    records: PrivateRecordStore,
    delivered: BTreeMap<NodeId, Stamps>,
    offered: BTreeMap<NodeId, (String, Stamps)>,
}

impl NotificationDelivery {
    pub(crate) fn open(storage: &Storage) -> io::Result<Self> {
        let records = storage.record_store("notification-deliveries", 1024)?;
        let mut delivered = BTreeMap::new();
        for id in records.ids()? {
            let actor = NodeId::parse(&id)?;
            if actor.to_string() != id {
                return Err(invalid_data("Invalid notification delivery identifier"));
            }
            let stamps = records
                .read(&id)?
                .ok_or_else(|| invalid_data("Notification delivery checkpoint missing"))?;
            delivered.insert(actor, stamps);
        }
        Ok(Self {
            records,
            delivered,
            offered: BTreeMap::new(),
        })
    }

    /// The caller holds the shared personal session lock before asking.
    /// A fresh offer replaces an abandoned offer, never a reading receipt.
    pub(crate) fn offer(&mut self, actor: NodeId, current: Stamps) -> io::Result<Option<String>> {
        let previous = self.delivered.get(&actor).copied().unwrap_or([None; 2]);
        self.offered.remove(&actor);

        if current
            .iter()
            .zip(previous)
            .any(|(stamp, old)| stamp.is_some() && *stamp != old)
        {
            let ticket = new_uuid();
            self.offered.insert(actor, (ticket.clone(), current));
            return Ok(Some(ticket));
        }

        // Record disappearance without waking the individual. A later
        // reappearance (for example after access is restored) can wake again.
        if current != previous {
            self.persist(actor, current)?;
        }
        Ok(None)
    }

    pub(crate) fn complete(
        &mut self,
        actor: NodeId,
        ticket: &str,
        success: bool,
    ) -> io::Result<()> {
        let (expected, stamps) = self.offered.get(&actor).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unknown private delivery ticket",
            )
        })?;
        if ticket != expected {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Invalid private delivery ticket",
            ));
        }

        let stamps = *stamps;
        if success {
            // Persist precisely the offered state, not an update that arrived
            // while inference was running. No private record is acknowledged.
            self.persist(actor, stamps)?;
        }
        self.offered.remove(&actor);
        Ok(())
    }

    fn persist(&mut self, actor: NodeId, stamps: Stamps) -> io::Result<()> {
        let new = !self.delivered.contains_key(&actor);
        let delivered = &mut self.delivered;
        self.records.write(&actor.to_string(), &stamps, new, || {
            delivered.insert(actor, stamps);
        })
    }
}
