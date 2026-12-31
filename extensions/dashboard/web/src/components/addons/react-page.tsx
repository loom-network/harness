import { lazy, Suspense } from "react";
import { Loading } from "@/components/feedback";
import { Empty } from "@/components/report";
import type { PageLink } from "@/lib/operations";
import views from "virtual:dashboard-addon-views";

export type AddonPageProps = { data: unknown };

const pages = new Map(Object.entries(views).map(([path, load]) => [path, lazy(load)]));

export function ReactPage({ link, data }: { link: PageLink } & AddonPageProps) {
  const Page = pages.get(`${link.addon}/${link.id}`);
  if (!Page) return <Empty>This dashboard build is missing the view for {link.title}.</Empty>;
  return (
    <Suspense fallback={<Loading label={"Loading " + link.title} />}>
      <Page data={data} />
    </Suspense>
  );
}
