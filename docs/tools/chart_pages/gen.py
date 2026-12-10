"""Writes the pages of the chart types of the manual: docs/pages/manual/page-set-editor/widgets/charts/<type>.md.

The settings tables come from the application's own table of options (see options.py), and the text of each type is in
content.py. The overview page, charts/index.md, is written by hand. Usage: python3 docs/tools/chart_pages/gen.py
"""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from options import OPTIONS, SERIES
from content import TYPES

OUT = pathlib.Path(__file__).resolve().parents[2] / 'pages' / 'manual' / 'page-set-editor' / 'widgets' / 'charts'
CN = {'Title':'Title','Legend':'Legend','XAxis':'X Axis','YAxis':'Y Axis','XValueAxis':'X Axis','Grid':'Grid','DataLabels':'Data Labels','Bars':'Bars','Areas':'Areas','Bins':'Bins','Funnel':'Funnel','Heatmap':'Heatmap','Treemap':'Treemap','Radar':'Radar','Pie':'Pie','Gauge':'Gauge','Scatter':'Scatter'}
FALLBACK = {
 ('Title','Size'):'The size of the title text, in points.', ('Title','Bold'):'Whether the title is bold.', ('Title','Colour'):'The color of the title.', ('Title','Alignment'):'Where the title sits across the chart.',
 ('Legend','Show the legend'):'Shows or hides the legend.', ('Legend','Position'):'Which side of the chart the legend is on.', ('Legend','Alignment'):'Where the legend sits along that side.', ('Legend','Size'):'The size of the legend text, in points.', ('Legend','Colour'):'The color of the legend text.',
 ('XAxis','Size'):'The size of the labels, in points.', ('XAxis','Colour'):'The color of the labels.', ('XAxis','When they do not fit'):'What the chart does when the labels are too long to show.', ('XAxis','Show the axis'):'Shows or hides the axis.', ('XAxis','Line colour'):'The color of the axis line.', ('XAxis','Line width'):'The thickness of the axis line, in points.',
 ('YAxis','Size'):'The size of the labels, in points.', ('YAxis','Colour'):'The color of the labels.', ('YAxis','Show the axis'):'Shows or hides the axis.', ('YAxis','Title'):'A title written beside the axis.', ('YAxis','Scale'):'Whether equal steps along the axis are equal amounts (**Linear**) or equal ratios (**Logarithmic**).', ('YAxis','Line colour'):'The color of the axis line.', ('YAxis','Line width'):'The thickness of the axis line, in points.',
 ('Grid','Show the grid'):'Shows or hides the grid lines behind the data.', ('Grid','Colour'):'The color of the grid lines.', ('Grid','Line width'):'The thickness of the grid lines, in points.', ('Grid','Line style'):'Whether the grid lines are solid, dashed or dotted.',
 ('DataLabels','Size'):'The size of the labels, in points.', ('DataLabels','Colour'):'The color of the labels.', ('DataLabels','Bold'):'Whether the labels are bold.',
 ('DataLabels','Show the value of each bar'):'Writes the value on each bar.', ('DataLabels','Show the labels'):'Shows or hides the labels on the slices.', ('DataLabels','Text'):'What each label says.',
 ('Bars','Increase'):'The color of a bar that goes up.', ('Bars','Decrease'):'The color of a bar that goes down.', ('Bars','Total'):'The color of a total bar.',
 ('Legend','Marker'):'The shape drawn beside each name.',
 ('DataLabels','Show the value of each point'):"Writes each point's value on the chart.", ('DataLabels','Hide labels that overlap'):'Leaves out a label that would be written over another.',
 ('Gauge','Show the ends of the scale'):'Shows or hides the numbers at the two ends of the scale.', ('Gauge','Unfilled arc colour'):'The color of the part of the arc that the value has not reached.', ('Gauge','Show the pointer'):'Shows or hides the needle.',
 ('Gauge','Segments'):'The colored parts of the scale. The first has only a color, and each after it has the number where it starts and a color.', ('Bars','Lines between the bars'):'How the lines that join one bar to the next are drawn.',
 ('Series','Mark the highest point'):'Marks the highest point of the series.', ('Series','Mark the lowest point'):'Marks the lowest point of the series.', ('Series','Line at the average'):'Draws a line across the chart at the average of the series.',
 ('Series','Line style'):'Whether the line is solid, dashed or dotted.', ('Series','Shape'):'The shape of each marker.', ('Series','Size'):'The size of each marker.',
}
def fmt_values(o):
    i = o['info']; k = i['kind']
    if k == 'toggle': return 'On or off' + (f" (default: {'on' if i.get('default') else 'off'})" if i.get('default') is not None else '')
    if k == 'number': return f"{i['min'].rstrip('0').rstrip('.')} to {i['max'].rstrip('0').rstrip('.')} (default: {i['default'].rstrip('0').rstrip('.')})"
    if k == 'optnum': return 'A number, or empty for automatic'
    if k == 'color': return 'A color (default from the theme)'
    if k == 'text': return 'Text'
    if k == 'choice': return ', '.join(i['values'])
    if k == 'segments': return 'A list of segments, each with a color and the number where it starts'
    return ''
def desc(o):
    comp = o['component'] or 'Series'; h = o['hint']
    if h: return h if h.endswith('.') else h + '.'
    return FALLBACK.get((comp, o['label']), '')
def applies(o, t): return not o['types'] or t in o['types']
def opts(comp, t): return [o for o in OPTIONS if o['component'] == comp and applies(o, t)]
def table(rows):
    s = '| Group | Setting | What it does | Values |\n| --- | --- | --- | --- |\n'
    for o in rows: s += f"| {o['group']} | **{o['label']}** | {desc(o)} | {fmt_values(o)} |\n"
    return s
def series_applies(o, t):
    if o['id'] == 'series.fill': return t == 'Line'
    if o['id'] == 'series.area_fill': return t in ('Area', 'Radar')
    g = o['group']
    if g == 'Highlights': return t in ('Line', 'Area', 'Bar')
    if g == 'Markers': return t in ('Line', 'Area', 'Scatter')
    return t in ('Line', 'Area')

NO_OVERRIDE = "Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**."
HIER = """## Where a setting's value comes from

Every setting in a chart's settings panel has a status line under its name that says where its value comes from:

- **Theme default**: nobody has set it, so the chart uses the theme's own value.
- **Set by** *a component*: the value comes from a component above this one, such as **Set by Axes**.
- **Can be overridden by** *components*: this component's own value reaches the components below it, which may set a value of their own.

A setting that you change is marked with a dot, and the dot becomes an undo button when you point at the row. Select it to take your value away, and the setting goes back to the value it had before. **Reset style** at the bottom of a panel does that for every setting of the component.
"""

def page(T):
    t = T['type']; slug = T['slug']
    comps = T['components']
    s = f"# {T['ui']}\n\n{T['intro']}\n\n![A {T['ui'].lower()}](images/{slug}-1.png)\n\n*{T['examples'][0][0]}*\n\n"
    s += f"To add one, choose **{T['ui']}** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).\n\n"
    s += "## What it needs from the data\n\nOn the **Data** tab of the series window, drag the columns of the query into these boxes:\n\n| Box | Required | What it holds |\n| --- | --- | --- |\n"
    for r in T['roles']: s += f"| **{r[0]}** | {r[1]} | {r[2]} |\n"
    s += "\nSee [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.\n\n"
    if len(T['examples']) > 1:
        s += "## More examples\n\n"
        for n, ex in enumerate(T['examples'][1:], 2):
            s += f"![Example {n}: a {T['ui'].lower()}](images/{slug}-{n}.png)\n\n*{ex[0]}*\n\n"
    if T['notes']:
        s += "## Good to know\n\n" + ''.join(f"- {n}\n" for n in T['notes']) + "\n"
    # components
    s += f"## The parts of a {T['ui'].lower()}\n\nThe **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).\n\n"
    both_axes = ('XAxis' in comps or 'XValueAxis' in comps) and 'YAxis' in comps
    listing = []
    for c in comps:
        if c in ('XAxis', 'XValueAxis') and both_axes: listing.append('**Axes**, with **X Axis** and **Y Axis** under it')
        elif c == 'YAxis' and both_axes: continue
        else: listing.append('**' + CN[c] + '**')
    listing.append('**Series**')
    s += ', '.join(listing[:-1]) + ' and ' + listing[-1] + '.\n\n'
    s += "The settings of the chart as a whole, which you see when you select the chart itself, are:\n\n| Group | Setting | What it does | Values |\n| --- | --- | --- | --- |\n"
    chart_opts = [o for o in OPTIONS if o['component'] is None and applies(o, t)]
    for o in chart_opts:
        if o['id'] == 'series.line_width': o = dict(o, group='Look')
        s += f"| {o['group']} | **{o['label']}** | {desc(o)} | {fmt_values(o)} |\n"
    s += "\nThe chart widget also has a **Background** color and a **Border**, like any widget, and a **Reset style** button.\n\n"
    done_axes = False
    for c in comps:
        if c in ('XAxis', 'XValueAxis') and both_axes and not done_axes:
            done_axes = True
            shared = [o for o in opts('XAxis', t) if o['id'].split('.',1)[1] in ('size','color','show','line_color','line_width') and o['info']['kind'] != 'text']
            # shared ones are those with a Y counterpart of the same label and group
            ylab = {(o['group'], o['label']) for o in opts('YAxis', t)}
            shared = [o for o in opts('XAxis', t) if (o['group'], o['label']) in ylab and o['info']['kind'] != 'text']
            s += "### Axes\n\nThe **Axes** part holds the settings that both axes have. It is the parent of **X Axis** and **Y Axis**.\n\n"
            if shared:
                s += table(shared) + "\n"
            s += ("**Overrides.** A value set on **Axes** is used by both axes, so its status line reads **Can be overridden by X Axis and Y Axis**. On an axis, a setting that comes from **Axes** reads **Set by Axes**. Set a value on the axis itself to override the one from **Axes** for that axis only; the axis then has a value of its own. If no value is set on either, the theme's default is used.\n\n")
            s += "![The Axes panel, with a label size set, and the X Axis panel, which takes it](images/chart-axes-set.png)\n\n" if slug in ('bar',) else ''
        label = 'Axes' if False else CN[c]
        if c == 'XValueAxis':
            rows = [o for o in OPTIONS if o['component'] == 'YAxis' and applies(o, 'Bar') and o['label'] not in ()]
            rows = [o for o in opts('YAxis', t)]
            s += "### X Axis\n\nThe scale of numbers along the bottom has the same settings as the **Y Axis** below it. Settings that both axes share can be set once on **Axes**, and this axis overrides them with a value of its own.\n\n"
            continue
        if c == 'YAxis':
            rows = opts('YAxis', t)
            note = ''
            if both_axes: note = "Settings that both axes share (see **Axes** above) take their value from **Axes** until you set one here. The rest belong to this axis alone.\n\n"
            if t in ('Line', 'Area', 'Bar'): note += "A series drawn against the **Right** side gets a second value axis, **Y Axis (Right)**, which has the same settings as this one, except that the axis is shown or hidden for both together.\n\n"
            if t == 'Radar': note = "On a radar chart this is the scale along each spoke.\n\n"
            s += f"### Y Axis\n\n{note}" + table(rows) + "\n"
            continue
        if c == 'XAxis':
            note = "Settings that both axes share (see **Axes** above) take their value from **Axes** until you set one here. The rest belong to this axis alone.\n\n" if both_axes else ''
            if t == 'Heatmap': note += "On a heatmap the x axis labels the columns, and the y axis labels the rows.\n\n"
            s += f"### X Axis\n\n{note}" + table(opts('XAxis', t)) + "\n"
            continue
        rows = opts(c, t)
        title = CN[c]
        extra = ''
        if c == 'Scatter': extra = ''
        s += f"### {title}\n\n"
        if rows: s += table(rows) + "\n"
        else: s += "This part has no settings of its own for this chart type.\n\n"
        s += NO_OVERRIDE + "\n\n"
    # series
    noun = T.get('series_noun', T['ui'].replace(' Chart', '') + ' Series')
    s += f"### Series\n\nThe **Series** part is the parent of the chart's series. Each series is a **{noun}**, listed under it by name.\n\n"
    s += "![The list of parts, with Series open to show its series](images/chart-series-expanded.png)\n\n"
    s += "Select a series to change it. Every series has:\n\n| Setting | What it does |\n| --- | --- |\n| **Show in the chart** | Leaves the series out without deleting it. |\n| **Name (optional)** | What the legend calls the series. |\n| **Colour** | The series' color. |\n"
    srows = [o for o in SERIES if series_applies(o, t)]
    if srows:
        s += "\nand these settings:\n\n" + table(srows) + "\n"
    else:
        s += "\nA " + T['ui'].lower() + " has no other settings for a series: how it looks is decided by the parts above.\n\n"
    if srows:
        s += "**Overrides.** The settings above can be set on **Series**, for every series at once, on a single series, and, when a series uses **Group by**, on each entry of it, such as one region's line. The most specific value wins. The status line says where the value comes from, for example **Set by Series**, or that it **Can be overridden by its entries**. If no value is set at any level, the theme's default is used.\n\n"
    else:
        s += "A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.\n\n"
    return s

for T in TYPES:
    (OUT / f"{T['slug']}.md").write_text(page(T))
print('wrote', len(TYPES))
