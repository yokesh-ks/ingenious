import type { Meta, StoryObj } from "@storybook/react-vite";
import { BrainIcon, ListTodoIcon, TerminalIcon, UsersIcon } from "lucide-react";
import { useState } from "react";
import { Plan, Reasoning, type StepState, Subagent, Tool, Trace } from "@/components/ai-elements/trace";

const meta: Meta<typeof Trace> = {
  title: "AI Elements/Trace",
  component: Trace,
  parameters: { layout: "padded" },
};

export default meta;
type Story = StoryObj<typeof Trace>;

function useToggle() {
  const [open, setOpen] = useState(false);
  return { open, onToggle: () => setOpen(!open) };
}

function Example({ state }: { state: StepState }) {
  const reasoning = useToggle();
  const tool = useToggle();
  const plan = useToggle();
  const helper = useToggle();
  return (
    <Trace className="max-w-md">
      <Reasoning
        {...reasoning}
        state="complete"
        icon={BrainIcon}
        label="Thought"
        header={<span className="font-medium">Thought</span>}
      >
        <p className="text-sm text-muted-foreground">Check the tests before editing.</p>
      </Reasoning>
      <Tool
        {...tool}
        state={state}
        icon={TerminalIcon}
        label="Run · npm test"
        header={
          <>
            <span className="font-medium">Run</span>
            <span>· npm test</span>
          </>
        }
      >
        <pre className="text-xs">12 passed</pre>
      </Tool>
      <Plan
        {...plan}
        state="running"
        icon={ListTodoIcon}
        label="Plan"
        header={<span className="font-medium">Plan</span>}
      />
      <Subagent
        {...helper}
        state="pending"
        icon={UsersIcon}
        label="Helper 1"
        header={<span className="font-medium">Helper 1</span>}
      />
    </Trace>
  );
}

export const Steps: Story = { render: () => <Example state="output-available" /> };
export const FailedTool: Story = { render: () => <Example state="output-error" /> };
