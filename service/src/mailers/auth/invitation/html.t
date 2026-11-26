<!DOCTYPE html>
<html lang="en">
  <body style="font-family: sans-serif; color: #111827; line-height: 1.5">
    <p>Hello,</p>
    <p>You are invited to join <strong>{{ company | escape_html }}</strong> on Zerpto.</p>
    <p>
      <a href="{{ accept_url | escape_html }}">Accept invitation</a>
    </p>
    <p>If the link does not work, copy this address into your browser:<br />{{ accept_url | escape_html }}</p>
    <p>The invitation expires in {{ expires_in_days }} days.</p>
  </body>
</html>
