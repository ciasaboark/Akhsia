# Image

An **Image** [widget](index.md) places a picture on the page, such as a company logo.

![The settings of an Image widget](images/widget-image.png)

## Choosing the picture

Under **File**, select **Browse** and choose a picture. Select **Clear** to remove it from the widget.

Akhsia then asks how the picture should be stored:

- **Embed** copies the picture into the report. The report carries its image with it, which makes it easy to share. If the
  same picture is embedded more than once in a report, Akhsia keeps one copy of it.
- **Link** remembers where the file is, and does not copy it. If you replace the file later, every report that links to it
  shows the new picture the next time it is opened.

The tutorial explains the choice in [Lay out the page](../../../tutorial/5-lay-out-the-page.md). If a linked file has moved or
been deleted, the widget shows a **Broken link** message, and you can choose the picture again.

## Settings

| Setting | What it does |
| --- | --- |
| **Fit** | How the picture fills the widget's frame. See below. |
| **Opacity** | How solid the picture is, from fully see-through to **100%**. |
| **Rendering Method** | Changes how the picture is drawn. The gear button opens the options. See below. |

### Fit

| Fit | What it does |
| --- | --- |
| **None** | Leaves the picture at its own size. |
| **Fill** | Stretches the picture to fill the frame exactly, even if that changes its proportions. |
| **Contain** | Scales the picture to fit entirely inside the frame, without cropping. This is the default. |
| **Cover** | Scales the picture to cover the whole frame, cropping what overflows. |

### Rendering methods

The **Rendering Method** is **Normal** unless you change it. The other methods change how the picture is drawn, for
a particular effect:

| Method | What it does |
| --- | --- |
| **Normal** | Prints the picture as it is. |
| **Grayscale** | Removes the color. Fewer gray levels give a flatter look. |
| **Dithering** | Draws the picture with dots, using an algorithm such as Floyd-Steinberg, Atkinson or Ordered. |
| **Halftone** | Draws the picture as the dots of a printing screen, with a choice of the dot shape, angle and frequency. |
| **Newsprint** | Draws the picture as if printed on newspaper, on toned paper. |

A preview in the options window shows the effect before you apply it.
