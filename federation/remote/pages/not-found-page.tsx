import { MagnifyingGlassIcon } from "@heroicons/react/24/outline";
import { buttonStyles, EmptyState } from "@zerpto/ui";
import { paths } from "../router";
import type { PageProps } from "./page-props";

export function NotFoundPage({ t, Link }: PageProps) {
  return (
    <EmptyState
      icon={MagnifyingGlassIcon}
      title={t.notFoundTitle}
      description={t.notFoundBody}
      action={
        <Link href={paths.overview} className={buttonStyles("secondary")}>
          {t.back}
        </Link>
      }
    />
  );
}
