ALTER TABLE management_members ADD COLUMN notification_mode TEXT NOT NULL DEFAULT 'ALL' CHECK(notification_mode IN ('ALL','IMPORTANT','OFF'));
ALTER TABLE management_report_marks ADD COLUMN member_important INTEGER NOT NULL DEFAULT 0;
