//! Deterministic prompt-injection screen. The normative rules live in
//! spec 06: stages validate, strip, separate hidden text, remove format
//! characters, normalize, extract links, then rule classes S1 to S11
//! over visible text, derived scan copies, decode-expanded surfaces,
//! and structural and link surfaces. This crate never makes a model
//! call. Phase 2 builds the crate; Phase 4 tunes severities against
//! the fixture baseline in prompt-injection-defense/.
