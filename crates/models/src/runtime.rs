//! The one ONNX Runtime environment of the program. Only one can be made in a process, so the
//! reading model and the search and sorting models are all given this one.
use ort::environment::Environment;
use std::sync::{Mutex, PoisonError};

pub(crate) fn environment() -> anyhow::Result<Environment> {
    static ONE: Mutex<Option<Environment>> = Mutex::new(None);
    let mut one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(environment) = one.as_ref() {
        return Ok(environment.clone());
    }
    // nothing leaves the computer: no telemetry
    let environment = ort::init().with_telemetry(false).build()?;
    *one = Some(environment.clone());
    Ok(environment)
}
