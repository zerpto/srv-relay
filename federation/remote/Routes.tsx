import type { ExtensionRoutesProps } from "@zerpto/ui/extension";
import { PageContainer } from "@zerpto/ui";
import { messages } from "./messages";
import { NotFoundPage } from "./pages/not-found-page";
import { OverviewPage } from "./pages/overview-page";
import type { PageProps } from "./pages/page-props";
import { matchRoute } from "./router";
import "./styles.css";

/**
 * The module the host loads (`./Routes`). It runs inside the host's `UiProvider` and extension
 * scope, so it adds neither.
 */
export default function Routes(props: ExtensionRoutesProps) {
  const route = matchRoute(props.path);
  const page: PageProps = { ...props, t: messages[props.locale] };
  return (
    <PageContainer>
      {route.page === "overview" && <OverviewPage {...page} />}
      {route.page === "not-found" && <NotFoundPage {...page} />}
    </PageContainer>
  );
}
