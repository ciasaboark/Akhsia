# Running in the background

A [schedule](index.md) only runs while Akhsia is running. This page describes the settings that help it stay available, and what to expect when
you close it.

## The scheduler settings

The master switch, the tray icon and starting at login are in [Preferences](../preferences/index.md). See [Scheduler settings](../preferences/scheduler.md).

## The system tray

With the tray icon on and available, closing the main window **hides** it instead of quitting. Akhsia keeps running, and so do
its schedules. The icon's menu has:

| Item | What it does |
| --- | --- |
| **Open Akhsia** | Shows the main window again. |
| **Scheduled Jobs** | Opens the **Scheduled Jobs** window. |
| **Exit** | Quits Akhsia, which stops the schedules. |

## Closing Akhsia

Without the tray icon, closing Akhsia stops its schedules. If you have any schedules, Akhsia asks first:

> **Close Akhsia?** Closing the application will prevent scheduled reports from running. Any in-progress jobs will be cancelled.

Choose **Cancel** to keep it open, or **Close Application** to quit.

## Notifications

See [Notifications settings](../preferences/notifications.md).
