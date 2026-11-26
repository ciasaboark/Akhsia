# Running in the background

A schedule only runs while Akhsia is running. This page describes the settings that help it stay available, and what to expect when
you close it.

## The scheduler settings

Choose **Edit** > **Preferences**, or press {{ key:preferences }}, and select **Scheduler**.

![The Scheduler settings](images/prefs-scheduler.png)

| Setting | What it does |
| --- | --- |
| **Enable scheduler** | The master switch. When it is off, no schedule runs, whatever its own switch says. It is on to begin with. When you save a schedule while it is off, Akhsia offers to turn it on. |
| **Enable system tray icon** | Puts an Akhsia icon in the system tray, and lets Akhsia keep running there when you close its window. A warning appears beside the switch if the desktop has no system tray to show it in. |
| **Start Akhsia at login** | Starts Akhsia when you log in to your computer, so that schedules run without you opening it. |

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

Akhsia can tell you when a scheduled job starts, finishes and fails. Choose **Edit** > **Preferences** and select
**Notifications**.

![The Notifications settings](images/prefs-notifications.png)

| Setting | What it does |
| --- | --- |
| **When a scheduled job starts** | Shows a notification when a job begins. |
| **When a scheduled job completes** | Shows a notification when a job has written its file. On every system but Windows it has a **Show in Folder** button. |
| **When a scheduled job fails** | Shows a notification, with the reason, when a job fails. |

All three are on to begin with. They are desktop notifications, so they use your system's own notification settings too.
