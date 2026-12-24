import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { t } from "@/i18n";
import { Config } from "./config";
import { Jobs } from "./jobs";
import { Memory } from "./memory";
import { Metrics } from "./metrics";

/** Automated AI reviews of the developer's pull requests. */
export function ReviewerPage() {
  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex flex-col gap-1 px-6 pt-6">
        <h1 className="text-xl font-medium">{t("layout.section.reviewer")}</h1>
        <p className="text-sm text-ink-muted">{t("reviewer.page.about")}</p>
      </header>
      <Tabs defaultValue="jobs" className="flex min-h-0 flex-1 flex-col gap-0">
        <TabsList className="mx-6 mt-4 self-start">
          <TabsTrigger value="jobs">{t("reviewer.jobs.title")}</TabsTrigger>
          <TabsTrigger value="config">{t("reviewer.config.title")}</TabsTrigger>
          <TabsTrigger value="memory">{t("reviewer.memory.title")}</TabsTrigger>
          <TabsTrigger value="metrics">{t("reviewer.metrics.title")}</TabsTrigger>
        </TabsList>
        <TabsContent value="jobs" className="min-h-0 flex-1 overflow-auto">
          <Jobs />
        </TabsContent>
        <TabsContent value="config" className="min-h-0 flex-1 overflow-auto">
          <Config />
        </TabsContent>
        <TabsContent value="memory" className="min-h-0 flex-1 overflow-auto">
          <Memory />
        </TabsContent>
        <TabsContent value="metrics" className="min-h-0 flex-1 overflow-auto">
          <Metrics />
        </TabsContent>
      </Tabs>
    </div>
  );
}
