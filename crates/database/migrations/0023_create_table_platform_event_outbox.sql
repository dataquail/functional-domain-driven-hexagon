CREATE TABLE "platform"."event_outbox" (
  "event_id" uuid NOT NULL,
  "handler" text NOT NULL,
  "tag" text NOT NULL,
  "payload" jsonb NOT NULL,
  "occurred_at" timestamp with time zone NOT NULL,
  "relayed_at" timestamp with time zone,
  "attempts" integer NOT NULL DEFAULT 0,
  "last_attempted_at" timestamp with time zone,
  PRIMARY KEY ("event_id", "handler")
);

CREATE INDEX "event_outbox_unrelayed_idx" ON "platform"."event_outbox"("occurred_at")
WHERE "relayed_at" IS NULL;

CREATE TABLE "platform"."event_deliveries" (
  "event_id" uuid NOT NULL,
  "handler" text NOT NULL,
  "delivered_at" timestamp with time zone NOT NULL DEFAULT now(),
  PRIMARY KEY ("event_id", "handler")
);
