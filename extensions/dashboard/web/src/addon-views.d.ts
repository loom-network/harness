declare module "virtual:dashboard-addon-views" {
  import type { ComponentType } from "react";

  const views: Record<string, () => Promise<{ default: ComponentType<{ data: unknown }> }>>;
  export default views;
}
