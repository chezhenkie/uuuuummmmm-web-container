//! Bridge line client per spec 02 section 6 and bridge spec 03:
//! demand and release with the 16-hex process instance, status poll
//! every 500 ms for phase ready with probe healthy, the repair-once
//! rule, and typed failures never retried blindly. The gate decision
//! point is built only when the bridge settles its form (Phase 6).
