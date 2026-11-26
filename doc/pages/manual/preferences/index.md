# Preferences

Preferences are the settings of Akhsia itself, as opposed to those of a report. Choose **Edit** > **Preferences**, or press
{{ key:preferences }}. The window lists its sections on the left; the magnifying glass at the top searches them. Changes take
effect at once.

| Section | What it holds |
| --- | --- |
| [Reports](#reports) | The author that new reports start with |
| [Table Layout](../table-layout/index.md#table-layout-settings) | Fonts, alternate rows and the minimap |
| [Formats](#formats) | How numbers, dates, times and other values are shown |
| [Scheduler](../scheduling/running-in-the-background.md) | Whether schedules run, the tray icon, and starting at login |
| [Notifications](../scheduling/running-in-the-background.md#notifications) | Notices about scheduled jobs |
| [Analytics](#analytics) | Sending anonymous usage and crash reports |
| [Desktop Integration](#desktop-integration) | Linux AppImage only |

## Reports

![The Reports settings](images/prefs-reports.png)

**Author Name** and **Author Contact** pre-fill the **Author** of every new report. The contact is optional. Select the pencil to
edit either.

## Formats

![The Formats settings](images/prefs-formats.png)

Formats decide how values are written in the Table Layout, in tables on printed pages, and in exports that do not use **Export Raw
Values**. Each kind of value has its own group. Where a group has a **Sample**, it shows an example and the result of your choice,
so you can see the effect as you change it.

| Group | What you choose |
| --- | --- |
| **Numbers** | **As is**, **Number**, **Currency**, **Percentage**, **Epoch seconds** or **Epoch milliseconds**. The last two show a number of seconds or milliseconds since 1970 as a date; **Epoch timezone** chooses the zone. Number and currency have a **Template**. |
| **Dates** | **System** follows your locale. Other choices, including **Custom**, use a **Pattern**. |
| **Times** | The same, for the time of day. |
| **Date-Times** | The same, for values with a date and a time. |
| **Durations** | How a length of time is shown, with its own reference window. |
| **Booleans** | **True / False**, **Yes / No**, or **Custom** with a **Label for true** and a **Label for false**. |
| **Strings** | **Trim whitespace** removes spaces at the start and end, and **Case** can leave text **As is** or change it to **Lower case**, **Upper case** or **Title case**. |
| **Null Values** | **Show null as** sets the text for SQL null, which is **NULL** to begin with. Empty text and zero are never treated as null. |

A custom **Pattern** is written with letters for the parts of a date or time. Select the question-mark button beside it for the
reference window, which lists every part with examples. If a pattern is not valid, the **Sample** says so and shows which format is
used in its place until you fix it.

!!! note "Formats and the page designs"

    A table column in the page set editor can have a format of its own, or **Default**, which inherits the one set here. A format set on a column applies to that column only;
    the Formats settings are the default for everything else.

## Analytics

![The Analytics settings](images/prefs-analytics.png)

Akhsia can send anonymous usage and crash reports to its developers so that they can fix problems. **Send analytics** turns it on and
off; it is up to you. Your name, computer name, reports, queries, connections and files are never included.

The **Analytics ID** is a random identifier that tells one installation from another, without saying who you are.
**Generate new Analytics ID** replaces it with a new one.

## Desktop Integration

On Linux, an AppImage build has an extra section. **Install desktop integration** adds Akhsia to your applications menu, and
**Make default app for .akh files** makes it open reports when you double-click them. The section is not shown for other builds.
