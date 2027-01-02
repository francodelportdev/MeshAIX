import { useEffect, useId, useRef, useState } from "react";
import { useI18n } from "../i18n/I18nContext";
import type { MessageKey } from "../i18n/languages";
import { BUTTON_CLASS } from "../project/buttons";
import { Dialog } from "../project/Dialog";
import { KeyField } from "./KeyField";
import { ModelField } from "./ModelField";
import { SelectField } from "./SelectField";
import { PrivacyNote } from "./PrivacyNote";
import { ProblemNotice } from "./ProblemNotice";
import {
  canSetReasoning,
  findDestination,
  isLocal,
  isSameServer,
  SERVICES,
  type ServiceKind,
} from "./services";
import { TextField } from "./TextField";
import type {
  ConnectionDraft,
  Connections,
  ReasoningLevel,
  SavedConnection,
} from "./useConnections";
import { useServer } from "./useServer";

const KINDS: { kind: ServiceKind; label: MessageKey; hint: MessageKey }[] = [
  { kind: "api", label: "connection.api", hint: "connection.apiHint" },
  { kind: "local", label: "connection.local", hint: "connection.localHint" },
];

const REASONING: { level: ReasoningLevel; label: MessageKey }[] = [
  { level: "none", label: "connection.reasoningNone" },
  { level: "low", label: "connection.reasoningLow" },
  { level: "high", label: "connection.reasoningHigh" },
  { level: "max", label: "connection.reasoningMax" },
];

type Fields = Pick<SavedConnection, "name" | "address" | "model" | "reasoning"> & { key: string };

function startFields(serviceName: string): Fields {
  const service = SERVICES.find(({ name }) => name === serviceName);
  return {
    name: service?.name ?? "",
    address: service?.address ?? "",
    model: "",
    reasoning: null,
    key: "",
  };
}

type Required = "name" | "address" | "model";

interface Spent {
  tokens: number;
}

/** Adds a connection, or changes a saved one, and tries it before saving. */
export function ConnectionForm({
  connection,
  connections,
  hasBack,
  onDone,
  onClose,
}: {
  /** The one to change, or undefined for a new one. */
  connection: SavedConnection | undefined;
  connections: Connections;
  /** Tells whether there is a list to go back to. */
  hasBack: boolean;
  onDone: () => void;
  onClose: () => void;
}) {
  const { language, t } = useI18n();
  const [kind, setKind] = useState<ServiceKind>(
    connection && isLocal(connection.address) ? "local" : "api",
  );
  const services = SERVICES.filter((service) => service.kind === kind);
  const [fields, setFields] = useState<Fields>(
    connection ? { ...connection, key: "" } : startFields(services[0].name),
  );
  /** The fields that were needed for something, which say if they are empty. */
  const [needed, setNeeded] = useState<Required[]>([]);
  const [isSaving, setIsSaving] = useState(false);
  const models = useServer<string[]>("list_models");
  const test = useServer<Spent>("test_connection");
  const firstKind = useRef<HTMLButtonElement>(null);

  const formId = useId();
  const result = useRef<HTMLDivElement>(null);

  useEffect(() => firstKind.current?.focus(), []);
  useEffect(() => {
    // In a small window it would be below what can be seen.
    if (test.answer) result.current?.scrollIntoView?.({ block: "nearest" });
  }, [test.answer]);

  const savedKey = connection?.key ?? "none";
  const isMoved = connection !== undefined && !isSameServer(connection.address, fields.address);
  const service = services.find(({ address }) => address === fields.address)?.name ?? "";
  const hasReasoning = canSetReasoning(fields.address);
  const draft: ConnectionDraft = {
    id: connection?.id ?? null,
    name: fields.name,
    address: fields.address,
    model: fields.model,
    reasoning: hasReasoning ? fields.reasoning : null,
    key: fields.key.trim() || null,
  };

  const change = (next: Partial<Fields>) => {
    setFields({ ...fields, ...next });
    connections.forgetProblem();
    // What the server said was about something else.
    test.forget();
    if ("address" in next || "key" in next) models.forget();
  };
  const pickService = (name: string) => {
    const isNamedByUser = fields.name !== "" && !SERVICES.some((one) => one.name === fields.name);
    const next = startFields(name);
    change(isNamedByUser ? { ...next, name: fields.name } : next);
  };
  const pickKind = (next: ServiceKind) => {
    if (next === kind) return;
    setKind(next);
    pickService(SERVICES.find((one) => one.kind === next)?.name ?? "");
  };

  const problemOf = (field: Required, text: MessageKey) =>
    needed.includes(field) && !fields[field].trim() ? t(text) : null;
  const canSend = (...required: Required[]) => {
    setNeeded(required);
    return required.every((field) => fields[field].trim());
  };
  const save = async () => {
    if (isSaving || !canSend("name", "address", "model")) return;
    test.forget();
    setIsSaving(true);
    const isSaved = await connections.save(draft);
    setIsSaving(false);
    if (isSaved) onDone();
  };
  const tryIt = () => {
    connections.forgetProblem();
    if (canSend("address", "model")) test.ask(draft);
  };
  const look = () => {
    if (canSend("address")) models.ask(draft);
  };

  const listProblem = models.answer && "problem" in models.answer ? models.answer.problem : null;
  const hasNoList = listProblem?.code === "wrong_address";
  const spent = test.answer && "value" in test.answer ? test.answer.value : null;
  const isFree = findDestination(fields.address, fields.model).to === "nobody";
  const number = new Intl.NumberFormat(language);
  return (
    <Dialog
      title={t("connection.title")}
      text={t("connection.text")}
      onClose={onClose}
      content={
        <form
          id={formId}
          noValidate
          className="mt-4 grid gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <div role="group" aria-label={t("connection.kind")} className="grid grid-cols-2 gap-2">
            {KINDS.map((option) => (
              <button
                key={option.kind}
                ref={option.kind === kind ? firstKind : undefined}
                type="button"
                aria-pressed={option.kind === kind}
                className="rounded-[10px] border border-transparent bg-raised p-3 text-left aria-pressed:border-accent aria-pressed:bg-accent-soft"
                onClick={() => pickKind(option.kind)}
              >
                <span className="block font-semibold">{t(option.label)}</span>
                <span className="text-[13px] text-muted">{t(option.hint)}</span>
              </button>
            ))}
          </div>
          <div className="grid grid-cols-2 items-start gap-2">
            <SelectField
              label={t("connection.service")}
              value={service}
              onChange={(event) => pickService(event.target.value)}
            >
              {services.map(({ name }) => (
                <option key={name}>{name}</option>
              ))}
              <option value="">{t("connection.otherService")}</option>
            </SelectField>
            <TextField
              label={t("connection.name")}
              value={fields.name}
              maxLength={60}
              problem={problemOf("name", "connection.needsName")}
              onChange={(event) => change({ name: event.target.value })}
            />
          </div>
          <TextField
            label={t("connection.address")}
            value={fields.address}
            inputMode="url"
            placeholder={kind === "local" ? "http://localhost:…/v1" : "https://…/v1"}
            className="font-mono text-[13px]"
            problem={problemOf("address", "connection.needsAddress")}
            onChange={(event) => change({ address: event.target.value })}
          />
          <KeyField
            value={fields.key}
            place={isMoved ? "none" : savedKey}
            isOptional={kind === "local"}
            isMoved={isMoved && savedKey !== "none"}
            onChange={(key) => change({ key })}
            onDelete={async () => connection !== undefined && connections.removeKey(connection.id)}
          />
          <ModelField
            value={fields.model}
            models={models.answer && "value" in models.answer ? models.answer.value : null}
            isLooking={models.isWaiting}
            problem={problemOf("model", "connection.needsModel")}
            onChange={(model) => change({ model })}
            onLook={look}
          />
          {hasReasoning && (
            <SelectField
              label={t("connection.reasoning")}
              note={t("connection.reasoningHint")}
              value={fields.reasoning ?? ""}
              onChange={({ target }) =>
                change({
                  reasoning: REASONING.find((one) => one.level === target.value)?.level ?? null,
                })
              }
            >
              <option value="">{t("connection.reasoningUsual")}</option>
              {REASONING.map(({ level, label }) => (
                <option key={level} value={level}>
                  {t(label)}
                </option>
              ))}
            </SelectField>
          )}
          {hasNoList && <p role="status">{t("connection.noList")}</p>}
          {listProblem && !hasNoList && <ProblemNotice problem={listProblem} />}
          <PrivacyNote address={fields.address} model={fields.model} />
          <p className="text-[13px] text-muted">
            {t(isFree ? "connection.testLocal" : "connection.testCost")}
          </p>
          <div ref={result} className="empty:hidden">
            <div role="status" className="empty:hidden">
              {test.isWaiting && t("connection.testing")}
              {spent && (
                <p className="rounded-lg border border-accent p-4 font-semibold">
                  {t("connection.works").replace("{tokens}", () => number.format(spent.tokens))}
                </p>
              )}
            </div>
            {test.answer && "problem" in test.answer && (
              <ProblemNotice problem={test.answer.problem} title={t("connection.worksNot")} />
            )}
          </div>
          {connections.problem && <ProblemNotice problem={connections.problem} />}
        </form>
      }
    >
      <button className={BUTTON_CLASS.main} type="submit" form={formId} aria-disabled={isSaving}>
        {t("connection.save")}
      </button>
      <button className={BUTTON_CLASS.other} onClick={test.isWaiting ? test.forget : tryIt}>
        {t(test.isWaiting ? "connection.stopTest" : "connection.test")}
      </button>
      <button className={BUTTON_CLASS.other} onClick={hasBack ? onDone : onClose}>
        {t(hasBack ? "connection.back" : "connection.close")}
      </button>
    </Dialog>
  );
}
