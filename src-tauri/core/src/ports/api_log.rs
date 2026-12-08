//! The API log: every provider call, refusal, back-off, long wait and cache hit, one line each,
//! for seeing what the app spends its budget on.

use std::time::SystemTime;

use crate::value_objects::ProviderId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApiLogKind {
    /// A request sent and answered.
    Call,
    /// A request sent that failed (the provider refused it, the network failed, a bad answer).
    Error,
    /// The provider answered "too fast": backing off, the same request goes again.
    Busy,
    /// Waiting for the per-minute limit (short gaps between calls aren't logged).
    Wait,
    /// Not sent: the day's budget is used.
    Refused,
    /// Answered from the cache, no call.
    Cache,
}

impl ApiLogKind {
    pub const ALL: [ApiLogKind; 6] = [ApiLogKind::Call, ApiLogKind::Error, ApiLogKind::Busy, ApiLogKind::Wait, ApiLogKind::Refused, ApiLogKind::Cache];

    pub fn code(self) -> &'static str {
        match self {
            ApiLogKind::Call => "CALL",
            ApiLogKind::Error => "ERROR",
            ApiLogKind::Busy => "BUSY",
            ApiLogKind::Wait => "WAIT",
            ApiLogKind::Refused => "REFUSED",
            ApiLogKind::Cache => "CACHE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiLogEntry {
    pub at: SystemTime,
    pub provider: ProviderId,
    pub kind: ApiLogKind,
    /// The budget feature it was for (`prices`, `identify`…).
    pub feature: String,
    /// What was asked and what came back. Never a key: adapters cut keys out of their errors,
    /// and the log redacts `apikey=` again.
    pub message: String,
}

pub trait ApiLog: Send + Sync {
    /// Appends an entry. Never fails: a log that can't be written must not stop a call.
    fn write(&self, entry: ApiLogEntry);
    /// The latest entries, oldest first (kept in memory since the app started).
    fn recent(&self) -> Vec<ApiLogEntry>;
    /// Where the log is, for showing.
    fn location(&self) -> String;
}
