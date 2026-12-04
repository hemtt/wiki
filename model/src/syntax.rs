use serde::{Deserialize, Serialize};

use super::{Call, Locality, Param, Return, Since};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Syntax {
    pub call: Call,
    pub ret: Return,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Param>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Param>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<Since>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<Locality>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_exec: Option<bool>,
}

impl Syntax {
    #[must_use]
    pub const fn new(
        call: Call,
        ret: Return,
        left: Option<Param>,
        right: Option<Param>,
        since: Option<Since>,
        effect: Option<Locality>,
        server_exec: Option<bool>,
    ) -> Self {
        Self {
            call,
            ret,
            left,
            right,
            since,
            effect,
            server_exec,
        }
    }

    #[must_use]
    pub const fn is_nular(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }

    #[must_use]
    pub const fn is_unary(&self) -> bool {
        self.left.is_none() ^ self.right.is_none()
    }

    #[must_use]
    pub const fn is_binary(&self) -> bool {
        self.left.is_some() && self.right.is_some()
    }

    #[must_use]
    pub const fn call(&self) -> &Call {
        &self.call
    }

    #[must_use]
    pub const fn ret(&self) -> &Return {
        &self.ret
    }

    #[must_use]
    pub const fn right(&self) -> Option<&Param> {
        self.right.as_ref()
    }

    #[must_use]
    pub const fn left(&self) -> Option<&Param> {
        self.left.as_ref()
    }

    #[must_use]
    pub const fn since(&self) -> Option<&Since> {
        self.since.as_ref()
    }

    pub fn since_mut(&mut self) -> &mut Since {
        self.since.get_or_insert_with(Since::default)
    }

    pub fn set_ret(&mut self, ret: Return) {
        self.ret = ret;
    }

    pub fn set_left(&mut self, left: Option<Param>) {
        self.left = left;
    }

    pub fn set_right(&mut self, right: Option<Param>) {
        self.right = right;
    }

    pub const fn set_since(&mut self, since: Option<Since>) {
        self.since = since;
    }

    pub fn collect_unknowns(&self, out: &mut Vec<String>) {
        self.ret.typ().collect_unknowns(out);
        if let Some(left) = &self.left {
            left.collect_unknowns(out);
        }
        if let Some(right) = &self.right {
            right.collect_unknowns(out);
        }
    }

    #[must_use]
    pub fn has_unknown_type(&self) -> bool {
        self.ret.typ().is_unknown()
            || self
                .left
                .as_ref()
                .is_some_and(super::param::Param::has_unknown_type)
            || self
                .right
                .as_ref()
                .is_some_and(super::param::Param::has_unknown_type)
    }
}
