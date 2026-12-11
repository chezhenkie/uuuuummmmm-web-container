//! Model adapter per spec 02 section 10: one OpenAI-compatible chat
//! completions client over reqwest with rustls, no provider SDK.
//! Request build, timeout, response cap, and JSON parse to answer and
//! quotes live here; the one-retry policy, temperature 0, quotation
//! verification, and record caps stay in webmoat record code. Phase 2.
