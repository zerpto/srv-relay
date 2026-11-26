<!DOCTYPE html>
<html lang="en">
  <body style="font-family: sans-serif; color: #111827; line-height: 1.5">
    <p>Hello {{ name | escape_html }},</p>
    <p>Choose a new password for your Zerpto account.</p>
    <p>
      <a href="{{ reset_url | escape_html }}">Reset password</a>
    </p>
    <p>If the link does not work, copy this address into your browser:<br />{{ reset_url | escape_html }}</p>
    <p>If you did not ask for this, ignore this message. Your password stays the same.</p>
  </body>
</html>
