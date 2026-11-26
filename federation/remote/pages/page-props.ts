import type { ExtensionRoutesProps } from "@zerpto/ui/extension";
import type { Messages } from "../messages";

export type PageProps = ExtensionRoutesProps & {
  t: Messages;
};
