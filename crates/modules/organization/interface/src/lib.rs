#![forbid(unsafe_code)]
//! The organization module's inbound adapters: the `organization`, `organizationAdmin` and
//! `invitations` groups under `/orgs`, `/admin/orgs` and `/invitations`, the CLI's `/cli/orgs`,
//! and the reaction that mails an invitation once it is committed.

pub mod cli;
pub mod events;
pub mod http;
