#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedEmail {
    pub html: String,
    pub text: String,
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const FONT: &str =
    "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";

/// A plain escaping template: every interpolated value is HTML-escaped in the HTML part and left
/// as is in the plaintext part.
pub fn invitation_email(accept_url: &str, expires_label: &str) -> RenderedEmail {
    let url = escape_html(accept_url);
    let expires = escape_html(expires_label);
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
  <body style="background-color:#f6f7f9;font-family:{FONT};margin:0;padding:24px 0">
    <div style="background-color:#ffffff;margin:0 auto;padding:32px;max-width:480px;border-radius:8px">
      <h1 style="font-size:22px;font-weight:600;color:#111827">You're invited</h1>
      <p style="font-size:14px;line-height:22px;color:#374151">You've been invited to join an organization. Click the button below to accept the invitation and become a member.</p>
      <p style="text-align:center;margin:28px 0">
        <a href="{url}" style="background-color:#111827;border-radius:6px;color:#ffffff;font-size:14px;font-weight:600;text-decoration:none;display:inline-block;padding:12px 20px">Accept invitation</a>
      </p>
      <p style="font-size:12px;line-height:18px;color:#6b7280">This invitation expires on {expires}.</p>
      <hr style="border-color:#e5e7eb;margin:24px 0" />
      <p style="font-size:12px;line-height:18px;color:#6b7280">If the button doesn't work, copy and paste this link into your browser:<br /><a href="{url}" style="color:#2563eb">{url}</a></p>
    </div>
  </body>
</html>
"#
    );
    let text = format!(
        "You're invited\n\nYou've been invited to join an organization. Accept the invitation and become a member:\n\n{accept_url}\n\nThis invitation expires on {expires_label}.\n"
    );
    RenderedEmail { html, text }
}
