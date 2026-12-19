import type { Meta, StoryObj } from "@storybook/react-vite";
import { DotMatrix, dotMatrixStates } from "@/components/ai-elements/dot-matrix";

const meta: Meta<typeof DotMatrix> = {
  title: "AI Elements/DotMatrix",
  component: DotMatrix,
  parameters: { layout: "centered" },
  tags: ["autodocs"],
  args: { state: "thinking" },
  argTypes: { state: { control: "select", options: dotMatrixStates } },
};

export default meta;
type Story = StoryObj<typeof DotMatrix>;

export const Single: Story = {};

export const AllStates: Story = {
  render: () => (
    <div className="grid grid-cols-4 gap-4 text-sm">
      {dotMatrixStates.map((state) => (
        <div key={state} className="flex items-center gap-2">
          <DotMatrix state={state} className="size-6" />
          <span className="text-muted-foreground">{state}</span>
        </div>
      ))}
    </div>
  ),
};
