import { MoreHorizontal } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { DataTable, type Column } from "../components/ui/DataTable";
import { LineChart } from "../components/ui/LineChart";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { Menu } from "../components/ui/Menu";
import { MetricIndicator } from "../components/ui/MetricIndicator";
import { PlanPreview } from "../components/ui/PlanPreview";
import { Popover } from "../components/ui/Popover";
import { SearchField } from "../components/ui/SearchField";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Select } from "../components/ui/Select";
import { Switch } from "../components/ui/Switch";
import { TextField } from "../components/ui/TextField";
import { useToast } from "../components/ui/Toast";
import { Tooltip } from "../components/ui/Tooltip";
import { EmptyState, ErrorState, LoadingState, UnavailableState } from "../components/ui/states";

function Block({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-sm font-medium text-muted">{title}</h2>
      <div className="flex flex-wrap items-start gap-4">{children}</div>
    </section>
  );
}

type SampleRow = { id: string; name: string; value: number };
const SAMPLE_ROWS: SampleRow[] = Array.from({ length: 500 }, (_, i) => ({
  id: String(i),
  name: `${i + 1}`,
  value: (i * 37) % 101,
}));
const SAMPLE_TIMES = Array.from({ length: 60 }, (_, i) => 1_700_000_000 + i);
const SAMPLE_VALUES = SAMPLE_TIMES.map((_, i) => 40 + 25 * Math.sin(i / 6));

/** Galeria de revisão dos componentes. Todos os valores aqui são exemplos e estão marcados como tal. */
export function Gallery() {
  const { t, i18n } = useTranslation();
  const toast = useToast();
  const [choice, setChoice] = useState("a");
  const [on, setOn] = useState(true);
  const [checked, setChecked] = useState(false);
  const [dialog, setDialog] = useState(false);
  const [showPlan, setShowPlan] = useState(true);
  const g = (k: string) => t(`gallery.${k}`);
  const columns: Column<SampleRow>[] = [
    {
      id: "name",
      header: g("colItem"),
      cell: (r) => `${g("sampleItem")} ${r.name}`,
      sortValue: (r) => Number(r.name),
    },
    {
      id: "value",
      header: g("colValue"),
      cell: (r) => `${r.value}%`,
      sortValue: (r) => r.value,
      align: "right",
    },
  ];

  return (
    <div className="flex flex-col gap-8">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">{g("title")}</h1>
        <p className="text-sm text-muted">{g("note")}</p>
      </header>

      <Block title={g("buttons")}>
        <Button>{g("primary")}</Button>
        <Button variant="secondary">{g("secondary")}</Button>
        <Button variant="danger">{g("danger")}</Button>
        <Button variant="ghost">{g("ghost")}</Button>
        <Button disabled>{g("disabled")}</Button>
      </Block>

      <Block title={g("fields")}>
        <TextField label={g("name")} placeholder={g("example")} />
        <TextField label={g("name")} error={g("required")} defaultValue="" />
        <SearchField label={g("search")} />
        <Select
          label={g("choose")}
          value={choice}
          onValueChange={setChoice}
          options={[
            { value: "a", label: g("optionA") },
            { value: "b", label: g("optionB") },
          ]}
        />
        <SegmentedControl
          label={g("segments")}
          value={choice}
          onValueChange={setChoice}
          options={[
            { value: "a", label: g("optionA") },
            { value: "b", label: g("optionB") },
          ]}
        />
        <div className="flex flex-col gap-3">
          <Switch label={g("toggle")} checked={on} onCheckedChange={setOn} />
          <Checkbox label={g("check")} checked={checked} onCheckedChange={setChecked} />
        </div>
      </Block>

      <Block title={g("overlays")}>
        <Tooltip content={g("tooltipText")}>
          <Button variant="secondary">{g("tooltip")}</Button>
        </Tooltip>
        <Menu
          trigger={
            <Button variant="secondary" aria-label={g("menu")}>
              <MoreHorizontal aria-hidden="true" size={16} />
            </Button>
          }
          items={[
            { label: g("optionA"), onSelect: () => toast("success", g("optionA")) },
            { label: g("danger"), onSelect: () => setDialog(true), danger: true },
          ]}
        />
        <Popover trigger={<Button variant="secondary">{g("popover")}</Button>}>
          {g("popoverText")}
        </Popover>
        <Button variant="danger" onClick={() => setDialog(true)}>
          {g("dialog")}
        </Button>
        <ConfirmDialog
          open={dialog}
          onOpenChange={setDialog}
          title={g("dialogTitle")}
          description={g("dialogText")}
          confirmLabel={g("confirm")}
          cancelLabel={g("cancel")}
          onConfirm={() => toast("success", g("done"))}
          danger
        />
      </Block>

      <Block title={g("toasts")}>
        <Button variant="secondary" onClick={() => toast("success", g("done"))}>
          {g("success")}
        </Button>
        <Button variant="secondary" onClick={() => toast("partial", g("partialText"))}>
          {g("partial")}
        </Button>
        <Button variant="secondary" onClick={() => toast("failure", g("failureText"))}>
          {g("failure")}
        </Button>
      </Block>

      <Block title={g("metrics")}>
        <div className="w-80">
          <MetricIndicator
            label={g("sampleMetric")}
            value={42.5}
            unit="%"
            window={t("cpu.window", { seconds: "1,0" })}
            source={g("sampleSource")}
            sourceLabel={t("cpu.source")}
            unavailableText={t("cpu.unavailable")}
            locale={i18n.language}
          />
        </div>
        <div className="w-80">
          <MetricIndicator
            label={g("sampleMetric")}
            value={null}
            unit="%"
            window=""
            source={g("sampleSource")}
            sourceLabel={t("cpu.source")}
            unavailableText={t("cpu.unavailable")}
            unavailableReason={g("sampleReason")}
            locale={i18n.language}
          />
        </div>
      </Block>

      <Block title={g("states")}>
        <div className="w-72">
          <EmptyState title={g("emptyTitle")} detail={g("emptyDetail")} />
        </div>
        <div className="w-72">
          <LoadingState title={g("loading")} />
        </div>
        <div className="w-72">
          <ErrorState title={g("errorTitle")} detail={g("errorDetail")} />
        </div>
        <div className="w-72">
          <UnavailableState title={g("unavailableTitle")} reason={g("sampleReason")} />
        </div>
      </Block>

      <Block title={g("table")}>
        <div className="w-full max-w-xl">
          <DataTable
            columns={columns}
            rows={SAMPLE_ROWS}
            rowKey={(r) => r.id}
            caption={g("table")}
            height={260}
          />
        </div>
      </Block>

      <Block title={g("chart")}>
        <div className="w-full max-w-xl">
          <LineChart
            label={g("chart")}
            times={SAMPLE_TIMES}
            values={SAMPLE_VALUES}
            unit="%"
            yRange={[0, 100]}
          />
        </div>
      </Block>

      <Block title={g("plan")}>
        <div className="w-full max-w-xl">
          {showPlan ? (
            <PlanPreview
              title={g("planTitle")}
              items={[
                { id: "1", label: g("planItem1"), detail: g("planDetail") },
                { id: "2", label: g("planItem2"), detail: g("planDetail") },
              ]}
              confirmLabel={g("confirm")}
              cancelLabel={g("cancel")}
              emptyText={g("emptyDetail")}
              onConfirm={() => {
                toast("partial", g("partialText"));
                setShowPlan(false);
              }}
              onCancel={() => setShowPlan(false)}
            />
          ) : (
            <Button variant="secondary" onClick={() => setShowPlan(true)}>
              {g("showAgain")}
            </Button>
          )}
        </div>
      </Block>
    </div>
  );
}
