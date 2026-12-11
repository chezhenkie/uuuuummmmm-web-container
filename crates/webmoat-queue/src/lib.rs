//! One queue in webmoat with one FIFO lane per client, served
//! round-robin. A batch takes consecutive tasks from one lane only,
//! serial, never mixing clients (spec 02 section 5). Phase 2.
