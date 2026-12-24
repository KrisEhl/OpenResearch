use diesel::prelude::*;
use serde_json::Value;
use store::Store;
use system::error::Result;

use super::schema::{chat_messages, chat_turns, chat_usage_executions, chat_usage_samples};

#[derive(Debug, Clone, Queryable)]
pub struct CostTurn {
    pub id: String,
    pub session_id: String,
    pub client_turn_id: String,
    pub state: String,
    pub attempt_count: i64,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
    pub started_at: i64,
    pub completed_at: Option<i64>,
    pub parts: Value,
}

#[derive(Debug, Clone, Queryable)]
pub struct CostSample {
    pub turn_id: String,
    pub session_id: Option<String>,
    pub model: Option<String>,
    pub usage: Value,
}

pub fn cost_turns(store: &Store, sessions: &[String], since: i64) -> Result<Vec<CostTurn>> {
    Ok(chat_turns::table
        .inner_join(chat_messages::table.on(chat_messages::id.eq(chat_turns::assistant_message_id)))
        .filter(chat_turns::session_id.eq_any(sessions))
        .filter(chat_turns::created_at.ge(since))
        .order(chat_turns::created_at.desc())
        .select((
            chat_turns::id,
            chat_turns::session_id,
            chat_turns::client_turn_id,
            chat_turns::state,
            chat_turns::attempt_count,
            chat_turns::error_kind,
            chat_turns::error_message,
            chat_messages::created_at,
            chat_messages::completed_at,
            chat_messages::parts_json,
        ))
        .load(&mut *store.conn())?)
}

pub fn cost_samples(store: &Store, since: i64) -> Result<Vec<CostSample>> {
    Ok(chat_usage_samples::table
        .inner_join(
            chat_usage_executions::table
                .on(chat_usage_executions::execution_id.eq(chat_usage_samples::execution_id)),
        )
        .left_join(chat_turns::table.on(chat_turns::id.eq(chat_usage_executions::turn_id)))
        .filter(
            chat_usage_samples::recorded_at
                .ge(since)
                .or(chat_usage_samples::recorded_at
                    .is_null()
                    .and(chat_turns::created_at.ge(since))),
        )
        .select((
            chat_usage_executions::turn_id,
            chat_turns::session_id.nullable(),
            chat_usage_samples::model,
            chat_usage_samples::usage_json,
        ))
        .load(&mut *store.conn())?)
}
