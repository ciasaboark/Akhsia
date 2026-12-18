# Installation

Akhsia runs on Windows and Linux, on 64-bit x86 computers. Download it from the
[Akhsia home page](https://apps.phobotic.io/akhsia/#download), which picks the right file for your computer and lists
the downloads for the other systems too.

## Choose a download

| System | Download | Best for |
| --- | --- | --- |
| Windows | **Installer** (`-setup.exe`) | Most people. Adds Akhsia to the Start menu and keeps it up to date. |
| Windows | **Portable** (`-portable.zip`) | Running from a folder or a USB drive, or on a computer where you can't install programs. |
| Linux | **AppImage** (`.AppImage`) | Every Linux distribution. One file, nothing to install. |

## Install Akhsia

=== "Windows installer"

    1. Download the installer, `Akhsia-<version>-windows-amd64-setup.exe`.
    2. Open the downloaded file.

        Windows may show **Windows protected your PC**, because it doesn't recognise the program's publisher yet.
        Click **More info**, then **Run anyway**.

    3. Akhsia installs without asking any questions, and starts when it is done.

    The installer:

    - installs Akhsia for your Windows account only, so it doesn't need an administrator;
    - adds Akhsia to the Start menu and the desktop;
    - lets you open reports (`.akh` files) with Akhsia. If another program already opens `.akh` files, it stays the
      default. To change that, right-click a report, choose **Open with**, and pick Akhsia.

    If an older version of Akhsia is installed, the installer replaces it and keeps your settings. If Akhsia is running,
    the installer offers to close it first.

=== "Windows portable"

    1. Download the zip file, `Akhsia-<version>-windows-amd64-portable.zip`.
    2. Right-click it and choose **Extract All**. Put the extracted **Akhsia** folder wherever you like, such as your
       Documents folder or a USB drive.
    3. Open the **Akhsia** folder and run **Akhsia.exe**.

        The first time, Windows may show **Windows protected your PC**. Click **More info**, then **Run anyway**.

    !!! note "The portable version stays in its folder"
        The portable version keeps its settings, saved connections and schedules inside its own folder, next to
        `Akhsia.exe`. Copy the folder, and everything comes with it. Windows doesn't know it is there: it isn't in the
        Start menu, and reports don't open with it when you double-click them.

=== "Linux AppImage"

    1. Download the AppImage, `Akhsia-<version>-linux-amd64.AppImage`.
    2. Make it executable. In most file managers, open the file's **Properties** and turn on **Allow executing file as
       program**, or something similar. Or, in a terminal:

        ```bash
        chmod +x Akhsia-*-linux-amd64.AppImage
        ```

    3. Double-click the file, or run it from a terminal:

        ```bash
        ./Akhsia-*-linux-amd64.AppImage
        ```

    To add Akhsia to your applications menu, and have reports (`.akh` files) open in it, choose **Edit** >
    **Preferences** > **Desktop Integration**; see [Desktop Integration settings](../manual/preferences/desktop-integration.md).
    First move the AppImage to where you will keep it, such as `~/Applications`, because the menu entry points to the
    file where it is.

    !!! note "If the AppImage doesn't start"
        Some distributions don't include FUSE 2, which AppImages use to run. If running the file from a terminal
        mentions `libfuse.so.2`, install it: on Debian and Ubuntu, the package is `libfuse2` (`libfuse2t64` on
        Ubuntu 24.04 and later); on Fedora, `fuse-libs`; on openSUSE, `libfuse2`; on Arch Linux, `fuse2`.

## Check a download

The home page shows each file's **SHA-256**, a fingerprint of the file. If the file you downloaded has the same
fingerprint, it arrived complete and unchanged.

=== "Windows"

    Open **PowerShell**, and run `Get-FileHash` with the file's name:

    ```powershell
    Get-FileHash "$HOME\Downloads\Akhsia-1.0.0-windows-amd64-setup.exe"
    ```

    Compare the **Hash** it shows with the one on the home page. Windows shows it in capitals, which makes no difference.

=== "Linux"

    In a terminal, run `sha256sum` with the file's name:

    ```bash
    sha256sum ~/Downloads/Akhsia-1.0.0-linux-amd64.AppImage
    ```

    Compare the long number it shows with the one on the home page.

You don't need to check the updates Akhsia installs by itself: it checks each update's signature before it installs it.

## Connect to your databases

Akhsia reads SQLite files with nothing else installed. To connect to other databases, such as SQL Server, PostgreSQL or
MySQL, install that database's **ODBC driver** on your computer. The database's maker provides it, and on Linux your
distribution often has it as a package. See [Adding and managing connections](../manual/connections/managing-connections.md).

## Updates

Akhsia looks for a new version each time it starts.

- The **installed** Windows version and the **AppImage** download and install a new version by themselves, then restart
  Akhsia in the new version. On Windows, Akhsia waits ten seconds before the update installs, so you can cancel it;
  the AppImage restarts after a ten-second countdown.
- The **portable** version tells you that a new version is available, and updates only when you say so.

To change this, choose **Edit** > **Preferences** and find **Updates**. **When updates are available** can be **Do
nothing**, **Notify** or **Download and install**, and **Check now** looks for a new version straight away.

## Uninstall Akhsia

=== "Windows installer"

    Open **Settings** > **Apps** > **Installed apps**, find **Akhsia**, and choose **Uninstall**.

    The uninstaller asks whether to remove your settings, saved connections and schedules too. Keep them if you plan to
    install Akhsia again. Your reports and exported files are never removed.

=== "Windows portable"

    Delete the **Akhsia** folder. Its settings, connections and schedules are inside it, and go with it.

=== "Linux AppImage"

    Delete the AppImage file.

    Akhsia keeps its settings, saved connections and schedules in `~/.config/akhsia` and `~/.local/share/akhsia`.
    Delete those folders too if you won't use Akhsia again. If you installed desktop integration, also delete
    `~/.local/share/applications/io.phobotic.akhsia.desktop` to remove Akhsia from the applications menu.

## Build Akhsia from source

To build Akhsia yourself, or to run it on a system that has no download, follow `INSTALL.md` in the top
folder of the source code.
