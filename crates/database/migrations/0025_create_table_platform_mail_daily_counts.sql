CREATE TABLE "platform"."mail_daily_counts" (
  "day" date PRIMARY KEY,
  "sent" integer NOT NULL CHECK ("sent" >= 0)
);
