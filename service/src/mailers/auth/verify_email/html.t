<!DOCTYPE html>
<html lang="en">
  <body style="font-family: sans-serif; color: #111827; line-height: 1.5">
    <p>Hello {{ name | escape_html }},</p>
    <p>Confirm your email address to finish creating your Zerpto account.</p>
    <p>
      <a href="{{ verify_url | escape_html }}">Confirm email address</a>
    </p>
    <p>If the link does not work, copy this address into your browser:<br />{{ verify_url | escape_html }}</p>
    <p>If you did not sign up, ignore this message.</p>
  </body>
</html>
