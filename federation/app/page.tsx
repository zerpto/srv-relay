import extension from "../extension.json";
import { urls } from "../lib/config";

export const dynamic = "force-dynamic";

/** Lists what this app serves. The extension's page itself only runs inside the web app. */
export default function Home() {
  const { manifest, remote } = urls();
  const links = [
    { label: "Manifest", href: manifest },
    { label: "Module Federation manifest", href: remote },
  ];
  return (
    <main>
      <h1>Relay extension</h1>
      <p>Its pages are loaded by the web app at {extension.route}.</p>
      <ul>
        {links.map(({ label, href }) => (
          <li key={href}>
            {label}: <a href={href}>{href}</a>
          </li>
        ))}
      </ul>
    </main>
  );
}
