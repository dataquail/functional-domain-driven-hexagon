use pretty_assertions::assert_eq;

use super::invitation_email::invitation_email;

#[test]
fn the_plaintext_part_carries_the_link_and_the_expiry_verbatim() {
    let email = invitation_email("https://app.test/invitations/a&b", "Jan 8, 2026");

    assert_eq!(
        email.text,
        "You're invited\n\nYou've been invited to join an organization. Accept the invitation and \
         become a member:\n\nhttps://app.test/invitations/a&b\n\nThis invitation expires on Jan 8, \
         2026.\n"
    );
}

#[test]
fn the_html_part_escapes_every_interpolated_value() {
    let email = invitation_email("https://x.test/?a=1&b=\"<'>", "<soon>");

    assert!(
        email
            .html
            .contains(r#"<a href="https://x.test/?a=1&amp;b=&quot;&lt;&#39;&gt;""#)
    );
    assert!(email.html.contains("expires on &lt;soon&gt;."));
    assert!(!email.html.contains("<soon>"));
}
