use std::sync::Arc;

use crate::db::{ChatStore, ChatsDb};
use crate::{Chats, QueueMessageRequest};
use agents::transcript::{OrxDisplay, OrxKind, OrxSource, ORX_MESSAGE_PREFIX};
use store::Store;
use system::error::{anyhow, Result};
use system::now_ms;
use turns::TurnOverrides;

pub const PREPARE_PREFIX: &str = "fresh-prepare-";
pub const START_PREFIX: &str = "fresh-start-";

fn note_path(project: &store::LocalProject, name: &str) -> std::path::PathBuf {
    projects::artifacts::dir(project)
        .join("handoff")
        .join(format!("{}.md", system::paths::slugify(name)))
}

fn orx_message(text: String, shown: &str, id: String) -> QueueMessageRequest {
    QueueMessageRequest {
        text: format!("{ORX_MESSAGE_PREFIX}{text}"),
        overrides: TurnOverrides::default(),
        attachments: Vec::new(),
        annotations: Vec::new(),
        client_turn_id: Some(id),
        orx: Some(OrxDisplay {
            text: shown.to_string(),
            source: OrxSource {
                kind: OrxKind::Message,
                from: None,
                status: None,
                post_ids: Vec::new(),
            },
        }),
    }
}

impl Chats {
    pub async fn fresh_from_record(
        self: &Arc<Self>,
        session_id: &str,
        prepare: bool,
    ) -> Result<()> {
        let store = Store::open()?;
        let session = store
            .get_chat_session(session_id)?
            .ok_or_else(|| anyhow!("chat session not found"))?;
        let project = ::projects::get_local_project(&store, &session.project_id)?
            .ok_or_else(|| anyhow!("This chat's project no longer exists."))?;
        let record = projects::research::path(&project);
        if !record.exists() {
            return Err(anyhow!(
                "This project has no research record, so there is nothing to start fresh from. Ask the agent to write it first; the Findings tab shows it."
            ));
        }
        let queued = ChatsDb(&store).list_queued_chat_messages_for_session(session_id)?;
        if queued
            .iter()
            .any(|row| row.client_turn_id.starts_with(START_PREFIX))
        {
            return Err(anyhow!("This chat is already about to start fresh."));
        }
        let member = ChatsDb(&store).get_swarm_member_by_session(session_id)?;
        let directs = ChatsDb(&store).get_swarm_by_session(session_id)?.is_some();
        let who = match (&member, directs) {
            (Some(member), _) => member.name.clone(),
            (None, true) => "director".to_string(),
            (None, false) => session_id.to_string(),
        };
        let note = note_path(&project, &who);
        drop(store);
        let agent = account::StoredAgentSelection {
            harness: session.harness,
            profile: session.profile_id,
            model: session.model,
            service_tier: session.service_tier,
            permission_mode: session.permission_mode,
            reasoning_level: session.reasoning_level,
        };

        if prepare {
            let text = format!(
                "The user is about to start this chat fresh: after this turn your conversation so far is gone and you continue from what is stored. In this one turn, and nothing else:\n\
                 1. Bring the research record at {record} up to date, including Next, Duties and Decisions. Run `orx research check`.\n\
                 2. Write a handoff note of at most 200 words to {note}: what you were in the middle of, what you would do next and why, and anything a successor could not find in the record, the board, `orx queue` or `orx runs`.\n\
                 Do not start, cancel or change any run. Then end your turn.",
                record = record.display(),
                note = note.display(),
            );
            self.steer_message(
                session_id,
                orx_message(
                    text,
                    "Getting ready to start fresh",
                    format!("{PREPARE_PREFIX}{}", now_ms()),
                ),
            )
            .await?;
        }

        let role = match (&member, directs) {
            (Some(member), _) => format!(
                "You are @{} in a swarm. Read the board with `swarm_read` and `swarm_who` before anything else.",
                member.name
            ),
            (None, true) => "You direct a swarm. Read the board with `swarm_read` and `swarm_who` before anything else.".to_string(),
            (None, false) => String::new(),
        };
        let text = format!(
            "This chat was started fresh by the user. Nothing from the earlier conversation is in your context, on purpose: plans and habits that are not written down no longer apply. {role}\n\n\
             What is stored is what counts. Read, in this order:\n\
             1. The research record: {record}. Its Goal, Where we stand, Next, Duties and Decisions are your brief. A duty that is not listed there is not yours.\n\
             2. The handoff note, if there is one: {note}.\n\
             3. `orx queue` and `orx runs`: what is running and waiting, and which of it you asked for.\n\n\
             Then say in two or three sentences where the work stands and what you will do next, and carry on.",
            record = record.display(),
            note = note.display(),
        );
        self.take_over(
            self.lock_submission(session_id).await,
            agent,
            orx_message(
                text,
                "Started fresh from the record",
                format!("{START_PREFIX}{}", now_ms()),
            ),
            false,
            true,
        )
        .await?;
        Ok(())
    }
}
