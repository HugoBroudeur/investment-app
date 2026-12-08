//! What a background run (ticker lookups, price refresh) does after each step. The presentation
//! layer runs every such job with the same loop: step, then follow `control()`.

use std::time::Duration;

pub enum Control {
    /// Go on with the next step.
    Next,
    /// That item failed: leave it out of this run and go on.
    Skip(String),
    /// Try the same step again after this long.
    Wait(Duration),
    /// The run is over (done or stopped).
    End,
}

pub trait RunStep {
    fn control(&self) -> Control;
}
