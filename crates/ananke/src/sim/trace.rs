//! След боя: те же события и поля, что у `gcsimref trace`, для сверки с gcsim.

#[derive(Clone, Default)]
pub struct Trace {
    pub lines: Vec<String>,
}
