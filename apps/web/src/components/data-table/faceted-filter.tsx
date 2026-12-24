import type { Column, RowData } from "@tanstack/react-table";
import { Check, PlusCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
} from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { number, t } from "@/i18n";
import { cn } from "@/lib/utils";
import type { DataTableFeatures } from "./features";

export type FacetOption = { value: string; label: string };

/** Filters a column to rows whose value is one of the chosen options. */
export function DataTableFacetedFilter<TData extends RowData, TValue>({
  column,
  title,
  options,
}: {
  column: Column<DataTableFeatures, TData, TValue>;
  title: string;
  options?: FacetOption[];
}) {
  const counts = column.getFacetedUniqueValues();
  const choices: FacetOption[] =
    options ?? [...counts.keys()].map((value) => ({ value: String(value), label: String(value) }));
  const chosen = new Set((column.getFilterValue() as string[] | undefined) ?? []);
  const toggle = (value: string) => {
    const next = new Set(chosen);
    if (next.has(value)) next.delete(value);
    else next.add(value);
    column.setFilterValue(next.size ? [...next] : undefined);
  };
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="outline" size="sm" className="h-8 border-dashed">
          <PlusCircle aria-hidden="true" />
          {title}
          {chosen.size > 0 && (
            <Badge variant="secondary" className="ml-1 rounded-sm px-1 font-normal">
              {number(chosen.size)}
            </Badge>
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent className="w-56 p-0" align="start">
        <Command>
          <CommandInput placeholder={title} />
          <CommandList>
            <CommandEmpty>{t("web.table.noResults")}</CommandEmpty>
            <CommandGroup>
              {choices.map((option) => {
                const on = chosen.has(option.value);
                return (
                  <CommandItem key={option.value} onSelect={() => toggle(option.value)}>
                    <span
                      className={cn(
                        "flex size-4 items-center justify-center rounded-sm border border-line-strong",
                        on && "border-primary bg-primary text-primary-foreground",
                      )}
                    >
                      {on && <Check className="size-3" />}
                    </span>
                    <span className="flex-1">{option.label}</span>
                    <span className="font-mono text-xs text-ink-faint">
                      {number(counts.get(option.value) ?? 0)}
                    </span>
                  </CommandItem>
                );
              })}
            </CommandGroup>
            {chosen.size > 0 && (
              <>
                <CommandSeparator />
                <CommandGroup>
                  <CommandItem
                    onSelect={() => column.setFilterValue(undefined)}
                    className="justify-center"
                  >
                    {t("web.table.clearFilter")}
                  </CommandItem>
                </CommandGroup>
              </>
            )}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
