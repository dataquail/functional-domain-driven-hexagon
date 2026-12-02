/// What the Cloudflare `send_email` binding takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailBindingMessage {
    pub from_email: String,
    pub from_name: String,
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: String,
}

/// The `send_email` binding, present only inside a deployed Worker; this server never has it,
/// which is why `MAILER=cloudflare` is refused at boot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EmailBinding;

impl EmailBinding {
    pub fn is_available(&self) -> bool {
        false
    }
}
