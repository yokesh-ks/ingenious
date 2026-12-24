// The component gallery (#743): every component the app uses, in light and
// dark. A developer page, so its sample words are not translated.
import { Bot, FileText, Inbox, Search, Wrench } from "lucide-react";
import { type ReactNode, useState } from "react";
import { z } from "zod";
import { rules, useAppForm } from "@/components/form";
import { DotMatrix, dotMatrixStates } from "@/components/ai-elements/dot-matrix";
import { DataTable, DataTableColumnHeader, dataColumns } from "@/components/data-table";
import { VirtualList } from "@/components/virtual-list";
import { stepStates, Tool, Trace } from "@/components/ai-elements/trace";
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@/components/ui/accordion";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import { Input } from "@/components/ui/input";
import { Kbd } from "@/components/ui/kbd";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Skeleton } from "@/components/ui/skeleton";
import { Slider } from "@/components/ui/slider";
import { Spinner } from "@/components/ui/spinner";
import { Switch } from "@/components/ui/switch";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";

function Row({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-3">{children}</div>;
}

function ToolSteps() {
  const [open, setOpen] = useState<string | null>("running");
  return (
    <Trace>
      {stepStates.map((state) => (
        <Tool
          key={state}
          state={state}
          icon={Wrench}
          header={`cargo test (${state})`}
          label={`Run tests, ${state}`}
          open={open === state}
          onToggle={() => setOpen(open === state ? null : state)}
        >
          <pre className="font-mono text-xs">14 passed</pre>
        </Tool>
      ))}
    </Trace>
  );
}

type DemoRun = { id: string; name: string; state: string; cost: number };
const runCol = dataColumns<DemoRun>();
const runColumns = runCol.columns([
  runCol.accessor("name", {
    header: ({ column }) => <DataTableColumnHeader column={column} title="Run" />,
  }),
  runCol.accessor("state", {
    header: "State",
    filterFn: "oneOf",
    cell: (info) => (
      <Badge variant={info.getValue() as "live" | "done" | "fault"}>{info.getValue()}</Badge>
    ),
  }),
  runCol.accessor("cost", {
    header: ({ column }) => (
      <DataTableColumnHeader column={column} title="Cost" className="ml-auto" />
    ),
    cell: (info) => (
      <span className="block text-right tabular-nums">${(info.getValue() / 100).toFixed(2)}</span>
    ),
  }),
]);
const demoRuns = (n: number): DemoRun[] =>
  Array.from({ length: n }, (_, i) => ({
    id: `r${i}`,
    name: `Run ${i + 1}`,
    state: ["live", "done", "fault"][i % 3] ?? "live",
    cost: (i * 37) % 900,
  }));

function FormDemo() {
  const schema = z.object({
    name: rules.required(),
    key: z.string(),
    effort: z.string(),
    notify: z.boolean(),
  });
  const form = useAppForm({
    defaultValues: { name: "", key: "", effort: "balanced", notify: true },
    validators: { onChange: schema },
    onSubmit: async () => new Promise((done) => setTimeout(done, 800)),
  });
  return (
    <form
      className="grid max-w-md gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        void form.handleSubmit();
      }}
    >
      <form.AppField name="name">
        {(f) => <f.TextField label="Provider name" placeholder="OpenRouter" />}
      </form.AppField>
      <form.AppField name="key">
        {(f) => <f.SecretField label="API key" description="Kept in the system keychain." />}
      </form.AppField>
      <form.AppField name="effort">
        {(f) => (
          <f.SelectField
            label="Reasoning effort"
            choices={[
              { value: "fast", label: "Fast" },
              { value: "balanced", label: "Balanced" },
              { value: "deep", label: "Deep" },
            ]}
          />
        )}
      </form.AppField>
      <form.AppField name="notify">
        {(f) => <f.SwitchField label="Notify me when a run needs me" />}
      </form.AppField>
      <form.AppForm>
        <form.SubmitButton />
      </form.AppForm>
    </form>
  );
}

export const demos: Record<string, { title: string; render: () => ReactNode }> = {
  button: {
    title: "Button",
    render: () => (
      <Row>
        <Button>Allow once</Button>
        <Button variant="outline">Deny</Button>
        <Button variant="secondary">Open file</Button>
        <Button variant="ghost">Cancel</Button>
        <Button variant="destructive">Stop the agent</Button>
        <Button size="icon" aria-label="Search">
          <Search />
        </Button>
        <Button disabled>Saving</Button>
      </Row>
    ),
  },
  badge: {
    title: "Badge and agent states",
    render: () => (
      <Row>
        <Badge variant="live">Working</Badge>
        <Badge variant="decide">Needs you</Badge>
        <Badge variant="done">Done</Badge>
        <Badge variant="fault">Failed</Badge>
        <Badge variant="outline">Draft</Badge>
        <Badge variant="secondary">3 files</Badge>
      </Row>
    ),
  },
  "dot-matrix": {
    title: "Live matrix",
    render: () => (
      <div className="grid grid-cols-4 gap-4 text-sm">
        {dotMatrixStates.map((state) => (
          <span key={state} className="flex items-center gap-2">
            <DotMatrix state={state} label={state} className="size-5 text-live" />
            {state}
          </span>
        ))}
      </div>
    ),
  },
  trace: { title: "Agent steps", render: () => <ToolSteps /> },
  form: { title: "Form", render: () => <FormDemo /> },
  inputs: {
    title: "Inputs",
    render: () => (
      <div className="grid max-w-md gap-4">
        <div className="grid gap-1.5">
          <Label htmlFor="g-name">Project name</Label>
          <Input id="g-name" placeholder="ingenious" />
        </div>
        <div className="grid gap-1.5">
          <Label htmlFor="g-prompt">Prompt</Label>
          <Textarea id="g-prompt" placeholder="Ask Builder to change something" />
        </div>
        <Select defaultValue="balanced">
          <SelectTrigger aria-label="Reasoning effort">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="fast">Fast</SelectItem>
            <SelectItem value="balanced">Balanced</SelectItem>
            <SelectItem value="deep">Deep</SelectItem>
          </SelectContent>
        </Select>
        <Row>
          <Checkbox id="g-check" defaultChecked />
          <Label htmlFor="g-check">Run tests after each edit</Label>
        </Row>
        <Row>
          <Switch id="g-switch" />
          <Label htmlFor="g-switch">Compact rows</Label>
        </Row>
        <RadioGroup defaultValue="ask">
          {["ask", "auto", "read-only"].map((mode) => (
            <Row key={mode}>
              <RadioGroupItem value={mode} id={`g-${mode}`} />
              <Label htmlFor={`g-${mode}`}>{mode}</Label>
            </Row>
          ))}
        </RadioGroup>
        <Slider defaultValue={[60]} max={100} aria-label="Budget" />
      </div>
    ),
  },
  overlays: {
    title: "Dialog, menu and tooltip",
    render: () => (
      <TooltipProvider>
        <Row>
          <Dialog>
            <DialogTrigger asChild>
              <Button variant="outline">Open dialog</Button>
            </DialogTrigger>
            <DialogContent>
              <DialogHeader>
                <DialogTitle>Restore this checkpoint?</DialogTitle>
                <DialogDescription>
                  Files changed after it go back to how they were.
                </DialogDescription>
              </DialogHeader>
              <DialogFooter>
                <Button variant="outline">Keep working</Button>
                <Button>Restore</Button>
              </DialogFooter>
            </DialogContent>
          </Dialog>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="outline">Session menu</Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent>
              <DropdownMenuItem>Rename</DropdownMenuItem>
              <DropdownMenuItem>Share</DropdownMenuItem>
              <DropdownMenuItem variant="destructive">Delete</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button variant="ghost" size="icon" aria-label="Inbox">
                <Inbox />
              </Button>
            </TooltipTrigger>
            <TooltipContent>Inbox, 2 waiting</TooltipContent>
          </Tooltip>
          <Kbd>⌘K</Kbd>
        </Row>
      </TooltipProvider>
    ),
  },
  surfaces: {
    title: "Card, alert, tabs and accordion",
    render: () => (
      <div className="grid gap-4">
        <Card>
          <CardHeader>
            <CardTitle>Builder</CardTitle>
            <CardDescription>Works in ingenious with your approval.</CardDescription>
          </CardHeader>
          <CardContent className="flex items-center gap-3">
            <Avatar>
              <AvatarFallback>
                <Bot className="size-4" />
              </AvatarFallback>
            </Avatar>
            <Progress value={64} className="w-40" aria-label="Context used" />
          </CardContent>
        </Card>
        <Alert>
          <AlertTitle>The host restarted</AlertTitle>
          <AlertDescription>Running sessions picked up where they stopped.</AlertDescription>
        </Alert>
        <Tabs defaultValue="changes">
          <TabsList>
            <TabsTrigger value="changes">Changes</TabsTrigger>
            <TabsTrigger value="files">Files</TabsTrigger>
            <TabsTrigger value="terminal">Terminal</TabsTrigger>
          </TabsList>
          <TabsContent value="changes">3 files changed</TabsContent>
          <TabsContent value="files">The file tree</TabsContent>
          <TabsContent value="terminal">A terminal</TabsContent>
        </Tabs>
        <Accordion type="single" collapsible>
          <AccordionItem value="a">
            <AccordionTrigger>Why did the test fail?</AccordionTrigger>
            <AccordionContent>The test read the code before the host stored it.</AccordionContent>
          </AccordionItem>
        </Accordion>
        <ToggleGroup type="single" defaultValue="all" variant="outline">
          <ToggleGroupItem value="all">All</ToggleGroupItem>
          <ToggleGroupItem value="mine">Mine</ToggleGroupItem>
          <ToggleGroupItem value="waiting">Waiting</ToggleGroupItem>
        </ToggleGroup>
      </div>
    ),
  },
  "data-table": {
    title: "Data table",
    render: () => (
      <DataTable
        columns={runColumns}
        data={demoRuns(120)}
        getRowId={(r) => r.id}
        searchPlaceholder="Find a run"
        facets={[{ columnId: "state", title: "State" }]}
        selectable
        label="Runs"
      />
    ),
  },
  "virtual-list": {
    title: "Virtual list, 10,000 lines",
    render: () => (
      <VirtualList
        items={Array.from({ length: 10_000 }, (_, i) => `${i + 1}  compiling crate ${i % 97}`)}
        getKey={(line) => line}
        renderItem={(line) => <div className="px-3 font-mono text-xs leading-6">{line}</div>}
        className="h-80 rounded-lg border border-line bg-surface"
        stickToEnd
        label="Build output"
      />
    ),
  },
  "data-table-virtual": {
    title: "Data table, 10,000 rows",
    render: () => (
      <DataTable columns={runColumns} data={demoRuns(10_000)} virtual height={360} label="Runs" />
    ),
  },
  table: {
    title: "Table",
    render: () => (
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>File</TableHead>
            <TableHead className="text-right">Added</TableHead>
            <TableHead className="text-right">Removed</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {[
            ["tests/pairing.rs", 12, 4],
            ["src/pairing.rs", 3, 1],
          ].map(([file, added, removed]) => (
            <TableRow key={String(file)}>
              <TableCell className="font-mono text-xs">{file}</TableCell>
              <TableCell className="text-right text-added tabular-nums">{added}</TableCell>
              <TableCell className="text-right text-removed tabular-nums">{removed}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    ),
  },
  states: {
    title: "Empty, loading and separators",
    render: () => (
      <div className="grid gap-4">
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <FileText />
            </EmptyMedia>
            <EmptyTitle>No artifacts yet</EmptyTitle>
            <EmptyDescription>Ask an agent to make a page, and it shows here.</EmptyDescription>
          </EmptyHeader>
        </Empty>
        <Row>
          <Spinner />
          <Skeleton className="h-4 w-48" />
        </Row>
        <Separator />
      </div>
    ),
  },
};
