// Stable IDs are the only links stored by keymaps, pointer buttons and radial slots.
#[derive(Debug)]
struct Cmd {
    id: &'static str,
    title: &'static str,
    group: &'static str,
    detail: &'static str,
    scope: &'static str,
    aliases: &'static str,
    mode: &'static str,
    icon: usize,
    keys: &'static [&'static str],
}
const ACTIONS: &[Cmd] = &[
    Cmd {
        id: "brushfiles",
        title: "Import Brushes",
        detail: "Procreate brush or brushset",
        group: "Document",
        scope: "paint",
        aliases: "Procreate brush or brushset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "psdimport",
        title: "Import PSD",
        detail: "Add Photoshop layers",
        group: "Document",
        scope: "paint",
        aliases: "Add Photoshop layers",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "psdout",
        title: "Layered PSD",
        detail: "Export Photoshop copy",
        group: "Document",
        scope: "paint",
        aliases: "Export Photoshop copy",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vmove",
        title: "Move objects",
        detail: "Move objects",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vnode",
        title: "Edit nodes",
        detail: "Edit nodes",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vpen",
        title: "Pen",
        detail: "Pen",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vbrush",
        title: "Vector brush",
        detail: "Vector brush",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vrect",
        title: "Rectangle",
        detail: "Rectangle",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "voval",
        title: "Ellipse",
        detail: "Ellipse",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vpoly",
        title: "Polygon",
        detail: "Polygon",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vgrad",
        title: "Fill gradient",
        detail: "Fill gradient",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vtrim",
        title: "Trim path",
        detail: "Trim path",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "vnew",
        title: "Vector layer",
        detail: "Vector layer",
        aliases: "vector path",
        scope: "paint",
        group: "Vector",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "colorspace",
        title: "Color management",
        detail: "Color management",
        aliases: "profile ICC proof",
        scope: "paint",
        group: "Document",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "svgopen",
        title: "Import SVG",
        detail: "Import SVG",
        aliases: "vector path",
        scope: "paint",
        group: "Document",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "svgout",
        title: "Export static SVG",
        detail: "Export static SVG",
        aliases: "vector path",
        scope: "paint",
        group: "Document",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "toolwheel",
        title: "Tool Wheel",
        detail: "Tool Wheel",
        group: "Paint",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf wheel radial",
        icon: 4,
        keys: &["T"],
    },
    Cmd {
        id: "art1_0",
        title: "Line",
        detail: "Line",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art1_1",
        title: "Rectangle",
        detail: "Rectangle",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art1_2",
        title: "Round rect",
        detail: "Round rect",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art1_3",
        title: "Ellipse",
        detail: "Ellipse",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art1_4",
        title: "Triangle",
        detail: "Triangle",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art1_5",
        title: "Polygon",
        detail: "Polygon",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art1_6",
        title: "Star",
        detail: "Star",
        group: "Shapes and text",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf shape",
        icon: 15,
        keys: &[],
    },
    Cmd {
        id: "art2_0",
        title: "Lasso",
        detail: "Lasso",
        group: "Selection",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf selection freehand",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "art2_1",
        title: "Rect select",
        detail: "Rect select",
        group: "Selection",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf selection rectangle",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "art2_2",
        title: "Oval select",
        detail: "Oval select",
        group: "Selection",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf selection ellipse",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "art2_3",
        title: "Polygon select",
        detail: "Polygon select",
        group: "Selection",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf selection polygon",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "art2_4",
        title: "Magic wand",
        detail: "Magic wand",
        group: "Selection",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf selection wand",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "art3_1",
        title: "Perspective",
        detail: "Perspective",
        group: "Transform and deform",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf warp",
        icon: 16,
        keys: &[],
    },
    Cmd {
        id: "art3_2",
        title: "Mesh warp",
        detail: "Mesh warp",
        group: "Transform and deform",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf warp",
        icon: 16,
        keys: &[],
    },
    Cmd {
        id: "art4_0",
        title: "Hue & sat",
        detail: "Hue & sat",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_1",
        title: "Contrast",
        detail: "Contrast",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_2",
        title: "Balance",
        detail: "Balance",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_3",
        title: "Curves",
        detail: "Curves",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_4",
        title: "Levels",
        detail: "Levels",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_5",
        title: "Exposure",
        detail: "Exposure",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_6",
        title: "Gaussian",
        detail: "Gaussian",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_7",
        title: "Motion blur",
        detail: "Motion blur",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_8",
        title: "Sharpen",
        detail: "Sharpen",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art4_9",
        title: "Noise",
        detail: "Noise",
        group: "Adjustments and filters",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf effect filter",
        icon: 18,
        keys: &[],
    },
    Cmd {
        id: "art5_1",
        title: "Grid",
        detail: "Grid",
        group: "Drawing assistance",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf guides",
        icon: 22,
        keys: &[],
    },
    Cmd {
        id: "art5_2",
        title: "Symmetry",
        detail: "Symmetry",
        group: "Drawing assistance",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf guides",
        icon: 22,
        keys: &[],
    },
    Cmd {
        id: "art5_3",
        title: "1 point",
        detail: "1 point",
        group: "Drawing assistance",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf guides",
        icon: 22,
        keys: &[],
    },
    Cmd {
        id: "art5_4",
        title: "2 points",
        detail: "2 points",
        group: "Drawing assistance",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf guides",
        icon: 22,
        keys: &[],
    },
    Cmd {
        id: "art5_5",
        title: "3 points",
        detail: "3 points",
        group: "Drawing assistance",
        scope: "paint",
        mode: "press",
        aliases: "tool shelf guides",
        icon: 22,
        keys: &[],
    },
    Cmd {
        id: "selectarea",
        title: "Selection",
        detail: "Selection",
        scope: "paint",
        group: "Painting tools",
        aliases: "lasso wand polygon rectangle ellipse feather",
        mode: "press",
        icon: 13,
        keys: &["Shift+S"],
    },
    Cmd {
        id: "warp",
        title: "Transform",
        detail: "Transform",
        scope: "paint",
        group: "Painting tools",
        aliases: "move rotate perspective mesh flip scale",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+T"],
    },
    Cmd {
        id: "bucket",
        title: "Fill",
        detail: "Fill",
        scope: "paint",
        group: "Painting tools",
        aliases: "paint bucket ColorDrop",
        mode: "press",
        icon: 13,
        keys: &["G"],
    },
    Cmd {
        id: "gradient",
        title: "Gradient",
        detail: "Gradient",
        scope: "paint",
        group: "Painting tools",
        aliases: "Gradient",
        mode: "press",
        icon: 13,
        keys: &["Shift+G"],
    },
    Cmd {
        id: "shapes",
        title: "Shapes",
        detail: "Shapes",
        scope: "paint",
        group: "Painting tools",
        aliases: "line rounded circle polygon star",
        mode: "press",
        icon: 13,
        keys: &["Shift+F"],
    },
    Cmd {
        id: "smudge",
        title: "Smudge",
        detail: "Smudge",
        scope: "paint",
        group: "Painting tools",
        aliases: "Smudge",
        mode: "press",
        icon: 13,
        keys: &["V"],
    },
    Cmd {
        id: "liquify",
        title: "Liquify",
        detail: "Liquify",
        scope: "paint",
        group: "Painting tools",
        aliases: "Liquify",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+Shift+L"],
    },
    Cmd {
        id: "adjust",
        title: "Adjust",
        detail: "Adjust",
        scope: "paint",
        group: "Painting tools",
        aliases: "exposure levels color balance curves Gaussian motion blur sharpen noise",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+M"],
    },
    Cmd {
        id: "letter",
        title: "Text",
        detail: "Text",
        scope: "paint",
        group: "Painting tools",
        aliases: "Text",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+Shift+T"],
    },
    Cmd {
        id: "assistpaint",
        title: "Assist",
        detail: "Assist",
        scope: "paint",
        group: "Painting tools",
        aliases: "grid symmetry perspective",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "canvasedit",
        title: "Canvas",
        detail: "Canvas",
        scope: "paint",
        group: "Painting tools",
        aliases: "crop resize resample DPI undo history",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "times",
        title: "Frames",
        detail: "Frames",
        scope: "paint",
        group: "Painting tools",
        aliases: "onion skin holds playback range",
        mode: "press",
        icon: 27,
        keys: &[],
    },
    Cmd {
        id: "toolbox",
        title: "Tool Shelf",
        detail: "Tool Shelf",
        scope: "paint",
        group: "Painting tools",
        aliases: "Painting tools",
        mode: "press",
        icon: 13,
        keys: &["Shift+T"],
    },
    Cmd {
        id: "selectall",
        title: "Select all",
        detail: "Select all",
        scope: "paint",
        group: "Painting tools",
        aliases: "Select all",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+A"],
    },
    Cmd {
        id: "deselect",
        title: "Deselect",
        detail: "Deselect",
        scope: "paint",
        group: "Painting tools",
        aliases: "Deselect",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+D"],
    },
    Cmd {
        id: "inverse",
        title: "Invert selection",
        detail: "Invert selection",
        scope: "paint",
        group: "Painting tools",
        aliases: "Invert selection",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+Shift+I"],
    },
    Cmd {
        id: "copyarea",
        title: "Copy pixels",
        detail: "Copy pixels",
        scope: "paint",
        group: "Painting tools",
        aliases: "Copy pixels",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+C"],
    },
    Cmd {
        id: "copyvisible",
        title: "Copy merged",
        detail: "Copy merged",
        scope: "paint",
        group: "Painting tools",
        aliases: "Copy merged",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+Shift+C"],
    },
    Cmd {
        id: "cutarea",
        title: "Cut pixels",
        detail: "Cut pixels",
        scope: "paint",
        group: "Painting tools",
        aliases: "Cut pixels",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+X"],
    },
    Cmd {
        id: "pastearea",
        title: "Paste pixels",
        detail: "Paste pixels",
        scope: "paint",
        group: "Painting tools",
        aliases: "Paste pixels",
        mode: "press",
        icon: 13,
        keys: &["Ctrl+V"],
    },
    Cmd {
        id: "duparea",
        title: "Duplicate selection",
        detail: "Duplicate selection",
        scope: "paint",
        group: "Painting tools",
        aliases: "Duplicate selection",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "reference",
        title: "Reference image",
        detail: "Reference image",
        scope: "paint",
        group: "Painting tools",
        aliases: "palette harmony",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "artapply",
        title: "Finish edit",
        detail: "Finish current edit",
        scope: "paint",
        group: "Painting tools",
        aliases: "Apply preview",
        mode: "press",
        icon: 13,
        keys: &["Enter"],
    },
    Cmd {
        id: "artreset",
        title: "Reset preview",
        detail: "Reset preview",
        scope: "paint",
        group: "Painting tools",
        aliases: "Reset preview",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "rasterize",
        title: "Rasterize current layer",
        detail: "Rasterize current layer",
        scope: "paint",
        group: "Painting tools",
        aliases: "Rasterize current layer",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "quickshape",
        title: "QuickShape hold",
        detail: "QuickShape hold",
        scope: "paint",
        group: "Painting tools",
        aliases: "QuickShape hold",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "setref",
        title: "Set fill reference",
        detail: "Set fill reference",
        scope: "paint",
        group: "Painting tools",
        aliases: "Set fill reference",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "studio",
        title: "Brush Studio",
        group: "Brushes",
        scope: "all",
        detail: "Brush Studio",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &["Shift+U"],
    },
    Cmd {
        id: "brushcopy",
        title: "Duplicate brush",
        group: "Brushes",
        scope: "all",
        detail: "Duplicate brush",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "brushimport",
        title: "Import brush",
        group: "Brushes",
        scope: "all",
        detail: "Import brush",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "brushexport",
        title: "Export brush",
        group: "Brushes",
        scope: "all",
        detail: "Export brush",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "bookmark",
        title: "Bookmark brush size",
        group: "Brushes",
        scope: "all",
        detail: "Bookmark brush size",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "setimport",
        title: "Import loadout",
        group: "Brushes",
        scope: "all",
        detail: "Import loadout",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "setexport",
        title: "Export loadout",
        group: "Brushes",
        scope: "all",
        detail: "Export loadout",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "brushremove",
        title: "Delete custom brush",
        group: "Brushes",
        scope: "all",
        detail: "Delete custom brush",
        aliases: "brush library preset",
        mode: "press",
        icon: 13,
        keys: &[],
    },
    Cmd {
        id: "file",
        title: "Document menu",
        group: "Document",
        scope: "all",
        detail: "File paths, saving and export",
        icon: 0,
        aliases: "file",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "new",
        title: "New artwork",
        group: "Document",
        scope: "all",
        detail: "Start a blank drawing after confirmation",
        icon: 26,
        aliases: "create",
        mode: "press",
        keys: &["Ctrl+N"],
    },
    Cmd {
        id: "closedoc",
        title: "Close artwork",
        group: "Document",
        scope: "all",
        detail: "Close this drawing and return to a blank canvas",
        aliases: "close document",
        mode: "press",
        icon: 21,
        keys: &["Ctrl+W"],
    },
    Cmd {
        id: "recent",
        title: "Gallery · recent",
        group: "Document",
        scope: "all",
        detail: "Reopen a recent artwork",
        aliases: "recent files",
        mode: "press",
        icon: 0,
        keys: &[],
    },
    Cmd {
        id: "open",
        title: "Open document",
        group: "Document",
        scope: "all",
        detail: "Choose a local checkpoint path",
        icon: 0,
        aliases: "load reopen",
        mode: "press",
        keys: &["Ctrl+O"],
    },
    Cmd {
        id: "save",
        title: "Save",
        group: "Document",
        scope: "all",
        detail: "Write the current checkpoint",
        icon: 0,
        aliases: "write",
        mode: "press",
        keys: &["Ctrl+S"],
    },
    Cmd {
        id: "as",
        title: "Save as",
        group: "Document",
        scope: "all",
        detail: "Write a new checkpoint at another path",
        icon: 0,
        aliases: "copy",
        mode: "press",
        keys: &["Ctrl+Shift+S"],
    },
    Cmd {
        id: "png",
        title: "Export PNG",
        group: "Document",
        scope: "all",
        detail: "Save a still without guides",
        icon: 0,
        aliases: "image",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "sequence",
        title: "Export PNG sequence",
        group: "Document",
        scope: "all",
        detail: "Render the entire animation loop",
        icon: 9,
        aliases: "frames movie",
        mode: "press",
        keys: &["F12"],
    },
    Cmd {
        id: "exportwiggle",
        title: "Export wiggle",
        group: "Document",
        scope: "all",
        detail: "Include brush poses in exported images",
        icon: 7,
        aliases: "motion",
        mode: "toggle",
        keys: &[],
    },
    Cmd {
        id: "cancelio",
        title: "Cancel queued work",
        group: "Document",
        scope: "all",
        detail: "Stop pending file operations",
        icon: 21,
        aliases: "jobs",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "undo",
        title: "Undo",
        group: "Document",
        scope: "all",
        detail: "Reverse the last edit in the active mode",
        icon: 1,
        aliases: "history",
        mode: "press",
        keys: &["Ctrl+Z"],
    },
    Cmd {
        id: "redo",
        title: "Redo",
        group: "Document",
        scope: "all",
        detail: "Restore an undone change",
        icon: 2,
        aliases: "history",
        mode: "press",
        keys: &["Ctrl+Shift+Z", "Ctrl+Y"],
    },
    Cmd {
        id: "brush",
        title: "Brush",
        group: "Painting",
        scope: "paint",
        detail: "Resume painting with the selected brush",
        icon: 15,
        aliases: "ink pen",
        mode: "press",
        keys: &["B"],
    },
    Cmd {
        id: "erase",
        title: "Eraser",
        group: "Painting",
        scope: "paint",
        detail: "Round eraser. Adjust strength and softness in brush settings.",
        icon: 17,
        aliases: "rubber",
        mode: "press",
        keys: &["E"],
    },
    Cmd {
        id: "sample",
        title: "Eyedropper",
        group: "Painting",
        scope: "paint",
        detail: "Pick a color from the canvas",
        icon: 14,
        aliases: "pipette sample",
        mode: "toggle",
        keys: &["I"],
    },
    Cmd {
        id: "pick",
        title: "Temporary eyedropper",
        group: "Painting",
        scope: "paint",
        detail: "Hold and click to sample color",
        icon: 14,
        aliases: "picker",
        mode: "hold",
        keys: &["Alt"],
    },
    Cmd {
        id: "smaller",
        title: "Decrease size",
        group: "Painting",
        scope: "paint",
        detail: "Reduce brush radius by one pixel",
        icon: 24,
        aliases: "smaller thinner",
        mode: "repeat",
        keys: &["["],
    },
    Cmd {
        id: "bigger",
        title: "Increase size",
        group: "Painting",
        scope: "paint",
        detail: "Raise brush radius by one pixel",
        icon: 25,
        aliases: "bigger thicker",
        mode: "repeat",
        keys: &["]"],
    },
    Cmd {
        id: "less",
        title: "Decrease opacity",
        group: "Painting",
        scope: "paint",
        detail: "Lower brush opacity by five percent",
        icon: 24,
        aliases: "alpha",
        mode: "repeat",
        keys: &["Shift+["],
    },
    Cmd {
        id: "more",
        title: "Increase opacity",
        group: "Painting",
        scope: "paint",
        detail: "Raise brush opacity by five percent",
        icon: 25,
        aliases: "alpha",
        mode: "repeat",
        keys: &["Shift+]"],
    },
    Cmd {
        id: "swap",
        title: "Swap colors",
        group: "Painting",
        scope: "paint",
        detail: "Exchange current and previous paint",
        icon: 39,
        aliases: "foreground",
        mode: "press",
        keys: &["X"],
    },
    Cmd {
        id: "black",
        title: "Reset colors",
        group: "Painting",
        scope: "paint",
        detail: "Return to black and white",
        icon: 31,
        aliases: "default",
        mode: "press",
        keys: &["D"],
    },
    Cmd {
        id: "previous",
        title: "Previous brush",
        group: "Painting",
        scope: "paint",
        detail: "Switch back to the last preset",
        icon: 16,
        aliases: "last",
        mode: "press",
        keys: &["Shift+B"],
    },
    Cmd {
        id: "library",
        title: "Brush Library",
        group: "Painting",
        scope: "paint",
        detail: "Browse presets, favorites and recent brushes",
        icon: 15,
        aliases: "pencil",
        mode: "press",
        keys: &["J"],
    },
    Cmd {
        id: "brushes",
        title: "Brush settings",
        group: "Painting",
        scope: "paint",
        detail: "Edit size, opacity and wiggle for new marks",
        icon: 13,
        aliases: "studio",
        mode: "press",
        keys: &["U"],
    },
    Cmd {
        id: "color",
        title: "Color",
        group: "Painting",
        scope: "paint",
        detail: "Open the picker and saved palette",
        icon: 39,
        aliases: "swatches",
        mode: "press",
        keys: &["C"],
    },
    Cmd {
        id: "wig",
        title: "Brush wiggle",
        group: "Painting",
        scope: "paint",
        detail: "Toggle motion for subsequent strokes",
        icon: 7,
        aliases: "animated",
        mode: "toggle",
        keys: &["Shift+W"],
    },
    Cmd {
        id: "rename",
        title: "Rename layer",
        group: "Layers",
        detail: "Edit the selected layer name",
        aliases: "rename layer",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 4,
    },
    Cmd {
        id: "copylayer",
        title: "Duplicate layer",
        group: "Layers",
        detail: "Copy all drawings and masks",
        aliases: "copylayer layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+J"],
        icon: 27,
    },
    Cmd {
        id: "dellayer",
        title: "Delete layers",
        group: "Layers",
        detail: "Remove selected layers in all drawings",
        aliases: "dellayer layer",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 29,
    },
    Cmd {
        id: "layerup",
        title: "Move layer up",
        group: "Layers",
        detail: "Raise in the stack",
        aliases: "layerup layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+Up"],
        icon: 33,
    },
    Cmd {
        id: "layerdown",
        title: "Move layer down",
        group: "Layers",
        detail: "Lower in the stack",
        aliases: "layerdown layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+Down"],
        icon: 32,
    },
    Cmd {
        id: "solo",
        title: "Solo layers",
        group: "Layers",
        detail: "Isolate selected layers",
        aliases: "solo layer",
        scope: "all",
        mode: "toggle",
        keys: &[],
        icon: 5,
    },
    Cmd {
        id: "lock",
        title: "Lock layers",
        group: "Layers",
        detail: "Protect selected artwork",
        aliases: "lock layer",
        scope: "all",
        mode: "toggle",
        keys: &[],
        icon: 11,
    },
    Cmd {
        id: "alpha",
        title: "Alpha lock",
        group: "Layers",
        detail: "Paint within existing alpha",
        aliases: "alpha layer",
        scope: "all",
        mode: "toggle",
        keys: &[],
        icon: 19,
    },
    Cmd {
        id: "clip",
        title: "Clipping mask",
        group: "Layers",
        detail: "Clip to the base below",
        aliases: "clip layer",
        scope: "all",
        mode: "toggle",
        keys: &[],
        icon: 10,
    },
    Cmd {
        id: "mask",
        title: "Edit layer mask",
        group: "Layers",
        detail: "Paint to hide and erase to reveal",
        aliases: "mask layer",
        scope: "all",
        mode: "toggle",
        keys: &[],
        icon: 17,
    },
    Cmd {
        id: "dropmask",
        title: "Remove mask",
        group: "Layers",
        detail: "Restore all hidden content",
        aliases: "dropmask layer",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 21,
    },
    Cmd {
        id: "group",
        title: "Group layers",
        group: "Layers",
        detail: "Name a set of selected layers",
        aliases: "group layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+G"],
        icon: 10,
    },
    Cmd {
        id: "ungroup",
        title: "Ungroup",
        group: "Layers",
        detail: "Detach selected members",
        aliases: "ungroup layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+Shift+G"],
        icon: 10,
    },
    Cmd {
        id: "merge",
        title: "Merge down",
        group: "Layers",
        detail: "Combine compatible layers",
        aliases: "merge layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+E"],
        icon: 32,
    },
    Cmd {
        id: "import",
        title: "Import image",
        group: "Layers",
        detail: "Place an image on a new layer",
        aliases: "import layer",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+I"],
        icon: 26,
    },
    Cmd {
        id: "place",
        title: "Image placement",
        group: "Layers",
        detail: "Position or scale the source image",
        aliases: "place layer",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 3,
    },
    Cmd {
        id: "timelapse",
        title: "Time-lapse",
        group: "Document",
        detail: "Record, replay or export your painting process",
        aliases: "timelapse recording history replay video mp4",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 9,
    },
    Cmd {
        id: "paper",
        title: "Canvas texture",
        group: "Document",
        detail: "Choose paper for all frames",
        aliases: "texture grain paper cotton linen background",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 9,
    },
    #[cfg(target_os="ios")]
    Cmd {
        id: "photos",
        title: "Save to Photos",
        group: "Document",
        detail: "Save the current frame as PNG in Photos",
        aliases: "gallery export photo album camera roll",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 9,
    },
    #[cfg(not(target_os="ios"))]
    Cmd {
        id: "pictures",
        title: "Save to Pictures",
        group: "Document",
        detail: "Export the current frame as PNG to Pictures → ProWiggly",
        aliases: "gallery export photo album camera roll",
        scope: "all",
        mode: "press",
        keys: &[],
        icon: 9,
    },
    Cmd {
        id: "export",
        title: "Export artwork",
        group: "Document",
        detail: "Preview still and animated formats",
        aliases: "export gif apng mp4 png tiff webp jpeg animation",
        scope: "all",
        mode: "press",
        keys: &["Ctrl+Shift+E"],
        icon: 9,
    },
    Cmd {
        id: "addlayer",
        title: "New paint layer",
        group: "Painting",
        scope: "all",
        detail: "Add a layer to the selected frame",
        icon: 10,
        aliases: "paint layer",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "background",
        title: "Shared background",
        group: "Painting",
        scope: "all",
        detail: "Add static artwork across every frame",
        icon: 10,
        aliases: "background layer",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "visibility",
        title: "Layer visibility",
        group: "Painting",
        scope: "all",
        detail: "Show or hide the selected layer",
        icon: 5,
        aliases: "eye",
        mode: "toggle",
        keys: &[],
    },
    Cmd {
        id: "favorite",
        title: "Favorite brush",
        group: "Painting",
        scope: "paint",
        detail: "Add or remove the current favorite",
        icon: 19,
        aliases: "star",
        mode: "toggle",
        keys: &[],
    },
    Cmd {
        id: "swatch",
        title: "Save or remove swatch",
        group: "Painting",
        scope: "paint",
        detail: "Toggle the current paint color in the palette",
        icon: 39,
        aliases: "colors",
        mode: "toggle",
        keys: &[],
    },
    Cmd {
        id: "resetbrush",
        title: "Reset brush",
        group: "Painting",
        scope: "paint",
        detail: "Restore preset radius and opacity",
        icon: 31,
        aliases: "defaults",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "restore",
        title: "Reset panel positions",
        group: "Painting",
        scope: "all",
        detail: "Bring floating panels back within reach",
        icon: 11,
        aliases: "recover workspace",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "load",
        title: "Brush loadout palette",
        group: "Painting",
        scope: "paint",
        detail: "Open the radial brush palette. Select the center for the floating sidebar.",
        icon: 15,
        aliases: "radial",
        mode: "toggle",
        keys: &["R"],
    },
    Cmd {
        id: "sets",
        title: "Manage loadouts",
        group: "Painting",
        scope: "paint",
        detail: "Organize named brush sets",
        icon: 15,
        aliases: "favorites",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "quick",
        title: "QuickMenu",
        group: "Painting",
        scope: "paint",
        detail: "Open radial actions near the pointer",
        icon: 6,
        aliases: "wheel",
        mode: "toggle",
        keys: &["Q"],
    },
    Cmd {
        id: "pan",
        title: "Pan canvas",
        group: "Canvas",
        scope: "all",
        detail: "Hold and drag to move the view",
        icon: 5,
        aliases: "hand",
        mode: "hold",
        keys: &["Space"],
    },
    Cmd {
        id: "zoom",
        title: "Canvas view",
        group: "Canvas",
        scope: "all",
        detail: "Set exact zoom, rotation and reflection",
        icon: 3,
        aliases: "magnify",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "in",
        title: "Zoom in",
        group: "Canvas",
        scope: "all",
        detail: "Enlarge the view",
        icon: 3,
        aliases: "closer",
        mode: "repeat",
        keys: &["Equals"],
    },
    Cmd {
        id: "out",
        title: "Zoom out",
        group: "Canvas",
        scope: "all",
        detail: "Reduce the view",
        icon: 3,
        aliases: "farther",
        mode: "repeat",
        keys: &["Minus"],
    },
    Cmd {
        id: "ccw",
        title: "Rotate left",
        group: "Canvas",
        scope: "all",
        detail: "Turn the canvas 15 degrees counterclockwise",
        icon: 1,
        aliases: "spin",
        mode: "repeat",
        keys: &["Shift+Left"],
    },
    Cmd {
        id: "cw",
        title: "Rotate right",
        group: "Canvas",
        scope: "all",
        detail: "Turn the canvas 15 degrees clockwise",
        icon: 2,
        aliases: "spin",
        mode: "repeat",
        keys: &["Shift+Right"],
    },
    Cmd {
        id: "mirror",
        title: "Mirror canvas",
        group: "Canvas",
        scope: "all",
        detail: "Flip the view horizontally",
        icon: 31,
        aliases: "reflect",
        mode: "toggle",
        keys: &["F"],
    },
    Cmd {
        id: "fit",
        title: "Fit and reset",
        group: "Canvas",
        scope: "all",
        detail: "Center and reset canvas orientation",
        icon: 31,
        aliases: "view",
        mode: "press",
        keys: &["Home", "0"],
    },
    Cmd {
        id: "focus",
        title: "Focus mode",
        group: "Canvas",
        scope: "all",
        detail: "Hide workspace controls while drawing",
        icon: 12,
        aliases: "distraction free",
        mode: "toggle",
        keys: &["Tab", "H"],
    },
    Cmd {
        id: "layers",
        title: "Layers",
        group: "Canvas",
        scope: "all",
        detail: "Show paint and shared background layers",
        icon: 10,
        aliases: "stack",
        mode: "press",
        keys: &["L"],
    },
    Cmd {
        id: "annotate",
        title: "Annotation mode",
        group: "Annotations",
        scope: "all",
        detail: "Switch between painting and annotation tools",
        icon: 4,
        aliases: "markup",
        mode: "toggle",
        keys: &["N"],
    },
    Cmd {
        id: "visible",
        title: "Show annotations",
        group: "Annotations",
        scope: "all",
        detail: "Toggle all annotations and guides",
        icon: 5,
        aliases: "visibility",
        mode: "toggle",
        keys: &["Shift+N"],
    },
    Cmd {
        id: "pen",
        title: "Freehand note",
        group: "Annotations",
        scope: "note",
        detail: "Draw a freehand annotation",
        icon: 4,
        aliases: "pen",
        mode: "press",
        keys: &["B"],
    },
    Cmd {
        id: "line",
        title: "Straight line",
        group: "Annotations",
        scope: "note",
        detail: "Draw a line between two points",
        icon: 4,
        aliases: "ruler",
        mode: "press",
        keys: &["Shift+L"],
    },
    Cmd {
        id: "arrow",
        title: "Arrow",
        group: "Annotations",
        scope: "note",
        detail: "Draw a directional guide",
        icon: 4,
        aliases: "pointer",
        mode: "press",
        keys: &["A"],
    },
    Cmd {
        id: "distance",
        title: "Distance",
        group: "Annotations",
        scope: "note",
        detail: "Click twice or drag to measure length",
        icon: 4,
        aliases: "measure ruler",
        mode: "press",
        keys: &["M"],
    },
    Cmd {
        id: "angle",
        title: "Angle",
        group: "Annotations",
        scope: "note",
        detail: "Pick an arm, vertex and second arm",
        icon: 4,
        aliases: "measure",
        mode: "press",
        keys: &["Shift+M"],
    },
    Cmd {
        id: "rub",
        title: "Erase annotation",
        group: "Annotations",
        scope: "note",
        detail: "Remove individual notes",
        icon: 17,
        aliases: "eraser",
        mode: "press",
        keys: &["E"],
    },
    Cmd {
        id: "delnote",
        title: "Delete annotation",
        group: "Annotations",
        scope: "note",
        detail: "Remove the selected note",
        icon: 29,
        aliases: "remove",
        mode: "press",
        keys: &["Delete"],
    },
    Cmd {
        id: "thin",
        title: "Thinner notes",
        group: "Annotations",
        scope: "note",
        detail: "Reduce note width",
        icon: 24,
        aliases: "width",
        mode: "repeat",
        keys: &["["],
    },
    Cmd {
        id: "thick",
        title: "Thicker notes",
        group: "Annotations",
        scope: "note",
        detail: "Increase note width",
        icon: 25,
        aliases: "width",
        mode: "repeat",
        keys: &["]"],
    },
    Cmd {
        id: "measure",
        title: "Scale and DPI",
        group: "Annotations",
        scope: "note",
        detail: "Configure measurement units and scale",
        icon: 13,
        aliases: "calibrate",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "guides",
        title: "Measurement guides",
        group: "Annotations",
        scope: "note",
        detail: "Show or hide measurements",
        icon: 5,
        aliases: "visibility",
        mode: "toggle",
        keys: &[],
    },
    Cmd {
        id: "live",
        title: "Live wiggle",
        group: "Animation",
        scope: "all",
        detail: "Preview brush motion independently of playback",
        icon: 7,
        aliases: "freeze preview",
        mode: "toggle",
        keys: &["W"],
    },
    Cmd {
        id: "timeline",
        title: "Timeline",
        group: "Animation",
        scope: "all",
        detail: "Show the authored frame strip",
        icon: 9,
        aliases: "frames",
        mode: "toggle",
        keys: &["F6"],
    },
    Cmd {
        id: "timing",
        title: "Motion loop",
        group: "Animation",
        scope: "all",
        detail: "Adjust brush animation sampling",
        icon: 13,
        aliases: "timing",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "play",
        title: "Play or pause",
        group: "Animation",
        scope: "all",
        detail: "Play the authored animation",
        icon: 22,
        aliases: "playback",
        mode: "toggle",
        keys: &["Shift+Space", "F5"],
    },
    Cmd {
        id: "prev",
        title: "Previous frame",
        group: "Animation",
        scope: "all",
        detail: "Step back one drawing",
        icon: 24,
        aliases: "earlier",
        mode: "repeat",
        keys: &["Comma"],
    },
    Cmd {
        id: "next",
        title: "Next frame",
        group: "Animation",
        scope: "all",
        detail: "Step forward one drawing",
        icon: 25,
        aliases: "later",
        mode: "repeat",
        keys: &["Period"],
    },
    Cmd {
        id: "create",
        title: "New frame",
        group: "Animation",
        scope: "all",
        detail: "Insert a blank drawing",
        icon: 26,
        aliases: "add",
        mode: "press",
        keys: &["Ctrl+Insert"],
    },
    Cmd {
        id: "duplicate",
        title: "Duplicate frame",
        group: "Animation",
        scope: "all",
        detail: "Copy the current drawing",
        icon: 27,
        aliases: "clone",
        mode: "press",
        keys: &["Ctrl+Shift+D"],
    },
    Cmd {
        id: "remove",
        title: "Delete frame",
        group: "Animation",
        scope: "all",
        detail: "Remove the current drawing",
        icon: 29,
        aliases: "remove",
        mode: "press",
        keys: &["Ctrl+Delete"],
    },
    Cmd {
        id: "left",
        title: "Move frame left",
        group: "Animation",
        scope: "all",
        detail: "Reorder toward the beginning",
        icon: 24,
        aliases: "earlier",
        mode: "press",
        keys: &["Ctrl+Left"],
    },
    Cmd {
        id: "right",
        title: "Move frame right",
        group: "Animation",
        scope: "all",
        detail: "Reorder toward the end",
        icon: 25,
        aliases: "later",
        mode: "press",
        keys: &["Ctrl+Right"],
    },
    Cmd {
        id: "onion",
        title: "Onion skin",
        group: "Animation",
        scope: "all",
        detail: "Show the previous frame beneath this one",
        icon: 28,
        aliases: "ghost",
        mode: "toggle",
        keys: &["Shift+O"],
    },
    Cmd {
        id: "command",
        title: "Command palette",
        group: "Application",
        scope: "all",
        detail: "Find and run a workspace action",
        icon: 3,
        aliases: "search commands",
        mode: "press",
        keys: &["Ctrl+K"],
    },
    Cmd {
        id: "keys",
        title: "Keyboard shortcuts",
        group: "Application",
        scope: "all",
        detail: "Browse the current shortcut guide",
        icon: 11,
        aliases: "help keys",
        mode: "press",
        keys: &["F1"],
    },
    Cmd {
        id: "edit",
        title: "Edit shortcuts",
        group: "Application",
        scope: "all",
        detail: "Customize keymaps and resolve conflicts",
        icon: 11,
        aliases: "bindings",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "settings",
        title: "Settings",
        group: "Application",
        scope: "all",
        detail: "Personalize the workspace",
        icon: 11,
        aliases: "preferences",
        mode: "press",
        keys: &["Ctrl+Comma"],
    },
    Cmd {
        id: "appearance",
        title: "Appearance",
        group: "Application",
        scope: "all",
        detail: "Customize themes and accent colors",
        icon: 39,
        aliases: "theme",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "access",
        title: "Accessibility",
        group: "Application",
        scope: "all",
        detail: "Adjust scale, contrast and motion",
        icon: 11,
        aliases: "labels",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "radial",
        title: "Customize QuickMenu",
        group: "Application",
        scope: "all",
        detail: "Arrange the six radial actions",
        icon: 6,
        aliases: "slots",
        mode: "press",
        keys: &[],
    },
    Cmd {
        id: "gpu",
        title: "Reset GPU cache",
        group: "Application",
        scope: "all",
        detail: "Rebuild hardware canvas resources",
        icon: 31,
        aliases: "renderer",
        mode: "press",
        keys: &["F11"],
    },
    Cmd {
        id: "cancel",
        title: "Cancel or dismiss",
        group: "Application",
        scope: "all",
        detail: "Cancel an operation or dismiss a temporary interface",
        icon: 21,
        aliases: "close",
        mode: "press",
        keys: &["Escape"],
    },
];

fn cmd(id: &str) -> &'static Cmd {
    ACTIONS
        .iter()
        .find(|a| a.id == id)
        .expect("validated action")
}
impl Cmd {
    fn accepts(&self, note: bool) -> bool {
        self.scope == "all" || (self.scope == "note") == note
    }
    fn overlaps(&self, b: &Cmd) -> bool {
        self.scope == "all" || b.scope == "all" || self.scope == b.scope
    }
    fn context(&self) -> &'static str {
        match self.scope {
            "paint" => "Painting",
            "note" => "Annotation mode",
            _ => "Workspace",
        }
    }
    fn assignable(&self) -> bool {
        self.mode != "hold" && self.id != "cancel"
    }
}
fn chord(k: Key, m: egui::Modifiers) -> String {
    let key = match k {
        Key::OpenBracket | Key::OpenCurlyBracket => "[",
        Key::CloseBracket | Key::CloseCurlyBracket => "]",
        _ => k.name(),
    };
    format!(
        "{}{}{}{}",
        if m.ctrl || m.command { "Ctrl+" } else { "" },
        if m.alt { "Alt+" } else { "" },
        if m.shift { "Shift+" } else { "" },
        key
    )
}
fn valid_key(s: &str) -> bool {
    if s == "Alt" {
        return true;
    }
    let mut rest = s;
    let mut m = egui::Modifiers::NONE;
    for (prefix, flag) in [
        ("Ctrl+", &mut m.ctrl),
        ("Alt+", &mut m.alt),
        ("Shift+", &mut m.shift),
    ] {
        if let Some(x) = rest.strip_prefix(prefix) {
            *flag = true;
            rest = x;
        }
    }
    let Some(k) = Key::from_name(rest) else {
        return false;
    };
    !matches!(
        rest,
        "Escape"
            | "ShiftLeft"
            | "ShiftRight"
            | "SuperLeft"
            | "SuperRight"
            | "ControlLeft"
            | "ControlRight"
            | "AltLeft"
            | "AltRight"
            | "F10"
    ) && !(m.alt && (m.ctrl || matches!(rest, "F4" | "Space" | "Tab" | "Escape" | "Enter")))
        && !(m.ctrl && (rest == "Escape" || m.shift && rest == "Delete"))
        && (rest != "Tab" || s == "Tab")
        && chord(k, m) == s
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Keymap {
    version: u8,
    overrides: BTreeMap<String, Vec<String>>,
}
impl Default for Keymap {
    fn default() -> Self {
        Self {
            version: 1,
            overrides: Default::default(),
        }
    }
}
impl Keymap {
    fn keys(&self, a: &Cmd) -> Vec<String> {
        self.overrides
            .get(a.id)
            .cloned()
            .unwrap_or_else(|| a.keys.iter().map(|k| k.to_string()).collect())
    }
    fn lookup(&self, key: &str, note: bool) -> Option<&'static Cmd> {
        ACTIONS.iter().find(|a| {
            a.accepts(note)
                && self
                    .overrides
                    .get(a.id)
                    .map_or_else(|| a.keys.contains(&key), |v| v.iter().any(|s| s == key))
        })
    }
    fn conflicts(&self, a: &Cmd, keys: &[String]) -> Vec<&'static Cmd> {
        ACTIONS
            .iter()
            .filter(|b| {
                b.id != a.id && a.overlaps(b) && self.keys(b).iter().any(|k| keys.contains(k))
            })
            .collect()
    }
    fn valid(&self) -> bool {
        self.version == 1
            && self.overrides.iter().all(|(id, v)| {
                ACTIONS.iter().find(|a| a.id == id).is_some_and(|a| {
                    a.id != "cancel"
                        && v.len() <= 6
                        && v.iter().enumerate().all(|(i, s)| {
                            valid_key(s) && !v[..i].contains(s) && (s != "Alt" || a.id == "pick")
                        })
                        && self.conflicts(a, v).is_empty()
                })
            })
    }
    fn assign(&mut self, a: &Cmd, keys: Vec<String>, force: bool) -> Result<(), String> {
        let conflicts = self.conflicts(a, &keys);
        if !force && !conflicts.is_empty() {
            return Err(format!(
                "Already used by {}",
                conflicts
                    .iter()
                    .map(|b| format!("{} ({})", b.title, b.context()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let mut copy = self.clone();
        for b in conflicts {
            let mut v = self.keys(b);
            v.retain(|s| !keys.contains(s));
            copy.overrides.insert(b.id.into(), v);
        }
        copy.overrides.insert(a.id.into(), keys);
        if !copy.valid() {
            return Err(
                "Unsupported or reserved shortcut. Use up to six distinct bindings.".into(),
            );
        }
        *self = copy;
        Ok(())
    }
}
fn normalized(q: &str) -> String {
    q.to_lowercase()
        .replace("control", "ctrl")
        .replace(',', "comma")
        .replace('.', "period")
        .replace('-', "minus")
        .replace('=', "equals")
        .replace([' ', '+'], "")
}
fn score(a: &Cmd, k: &Keymap, query: &str) -> Option<usize> {
    let q = normalized(query);
    let t = normalized(a.title);
    if q.is_empty() {
        return Some(0);
    }
    if t == q || k.keys(a).iter().any(|s| normalized(s) == q) {
        return Some(0);
    }
    if t.starts_with(&q) {
        return Some(1);
    }
    if t.contains(&q) || normalized(a.aliases).contains(&q) {
        return Some(2);
    }
    if normalized(&format!(
        "{} {} {} {}",
        a.group,
        a.detail,
        a.context(),
        k.keys(a).join(" ")
    ))
    .contains(&q)
    {
        return Some(3);
    }
    let mut chars = t.chars();
    q.chars().all(|ch| chars.any(|c| c == ch)).then_some(4)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    version: u8,
    base: usize,
    tokens: [Option<[u8; 3]>; 9],
    opacity: u8,
}
impl ThemeFile {
    fn valid(&self) -> bool {
        self.version == 1 && self.base < 4 && (70..=100).contains(&self.opacity)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Options {
    keys: Keymap,
    maps: BTreeMap<String, Keymap>,
    themes: BTreeMap<String, ThemeFile>,
    extra: [Option<[u8; 3]>; 6],
    opacity: u8,
    slots: [String; 6],
    buttons: [String; 4],
    side: bool,
    scale: u16,
    contrast: bool,
    opaque: bool,
    labels: bool,
    large: bool,
    no_fx: bool,
    wheel: bool,
    touch:TouchOptions,
    rotate: bool,
    sensitivity: f32,
    pub footprint: bool,
    colors: Vec<[u8; 3]>,
    recent: Vec<String>,
    step: f32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            keys: Default::default(),
            maps: Default::default(),
            themes: Default::default(),
            extra: [None; 6],
            opacity: 96,
            slots: ["library", "erase", "layers", "sample", "undo", "color"].map(String::from),
            buttons: ["pan", "quick", "", ""].map(String::from),
            side: false,
            scale: 100,
            contrast: false,
            opaque: false,
            labels: false,
            large: false,
            no_fx: false,
            wheel: true,
            touch:Default::default(),
            rotate: true,
            sensitivity: 1.,
            footprint: true,
            colors: vec![],
            recent: vec![],
            step: 1.,
        }
    }
}
fn legal_name(n: &str) -> bool {
    !n.trim().is_empty() && n.chars().count() <= 40 && !n.chars().any(char::is_control)
}
impl Prefs {
    fn theme_file(&self) -> ThemeFile {
        let mut tokens = [None; 9];
        tokens[..3].copy_from_slice(&[self.accent, self.surround, self.surface]);
        tokens[3..].copy_from_slice(&self.opt.extra);
        ThemeFile {
            version: 1,
            base: self.theme,
            tokens,
            opacity: self.opt.opacity,
        }
    }
    fn apply_theme(&mut self, t: &ThemeFile) {
        self.theme = t.base;
        self.accent = t.tokens[0];
        self.surround = t.tokens[1];
        self.surface = t.tokens[2];
        self.opt.extra.copy_from_slice(&t.tokens[3..]);
        self.opt.opacity = t.opacity
    }
    fn valid_options(&self) -> bool {
        let o = &self.opt;
        self.theme_file().valid()
            && matches!(o.scale, 100 | 125 | 150 | 200)
            && o.keys.valid()
            && o.maps.len() <= 32
            && o.themes.len() <= 32
            && o.maps.iter().all(|(n, v)| legal_name(n) && v.valid())
            && o.themes.iter().all(|(n, v)| legal_name(n) && v.valid())
            && o.slots.iter().all(|s| {
                ACTIONS
                    .iter()
                    .any(|a| a.id == s && a.assignable() && a.scope != "note")
            })
            && o.buttons
                .iter()
                .all(|s| s.is_empty() || ACTIONS.iter().any(|a| a.id == s && a.id != "cancel"))
            && (0.25..=3.).contains(&o.sensitivity)
            && (1.0..=8.).contains(&o.step)
            && o.colors.len() <= 12
            && o.recent.len() <= 8
            && o.recent.iter().all(|id| ACTIONS.iter().any(|a| a.id == id))
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum SheetUi {
    Studio,
    Publish,
    Timelapse,
    Paper,
    Guide,
    Editor,
    Commands,
    Settings,
    New,
    Recover,
    Confirm,
    Recent,
    Failure,
}
#[derive(Default)]
pub(super) struct Controls {
    sheet: Option<SheetUi>,
    last: Option<SheetUi>,
    query: String,
    category: String,
    page: usize,
    selected: String,
    capture: bool,
    conflict: Option<Vec<String>>,
    notice: String,
    map_name: String,
    theme_name: String,
    path: String,
    advanced: bool,
    color_changing: bool,
    highlight: usize,
    first: bool,
    pan: bool,
    pub pick: bool,
    canvas: bool,
    previous: [f32; 3],
    last_color: Option<[f32; 3]>,
    pub base: Option<(f32, f32)>,
    suppress: bool,
    file_anchor:Option<Rect>,
    scrub:Option<(Pos2,f32,f32,bool)>,
    adjusted:Option<Instant>,
}
impl Workspace {
    fn hint(&self, id: &str) -> String {
        let a = cmd(id);
        let keys = self.prefs.opt.keys.keys(a);
        if keys.is_empty() {
            a.title.into()
        } else {
            format!("{} · {}", a.title, keys.join(" / "))
        }
    }
    fn show_sheet(&mut self, s: SheetUi) {
        self.panel = None;
        self.wheel = None;
        self.focus = false;
        let h = &mut self.ctrl;
        h.path.clear();
        h.sheet = Some(s);
        h.last = Some(s);
        h.query.clear();
        h.notice.clear();
        h.category.clear();
        h.highlight = 0;
        h.first = true;
        h.capture = false;
        h.conflict = None;
        h.pan = false;
        h.pick = false;
    }
    fn close_sheet(&mut self) {
        self.ctrl.sheet = None;
        self.ctrl.capture = false;
        self.ctrl.suppress = true;
    }
}

impl App {
    fn reason(&self, a: &Cmd) -> Option<&'static str> {
        let n = self.doc.selected_frame();
        let count = self.doc.authored_count();
        if !a.accepts(self.notes.active) {
            return Some(if self.notes.active {
                "Leave Annotation mode first"
            } else {
                "Enter Annotation mode first"
            });
        }
        if !self.pointer.is_empty() || self.pending_paint.is_some() {
            return Some("Finish the current stroke first");
        }
        let ix = self
            .doc
            .layers
            .iter()
            .position(|l| l.id == self.layer)
            .unwrap_or(0);
        match a.id {
            "merge" | "layerdown" | "clip" if ix == 0 => Some("Choose a layer above a base"),
            "layerup" if ix + 1 == self.doc.layers.len() => Some("Already at the top"),
            "place" if self.drawing_layer().is_none_or(|l| l.image.is_none()) => {
                Some("Select an imported image")
            }
            "dropmask" if self.drawing_layer().is_none_or(|l| !l.style.masked) => {
                Some("No mask on this layer")
            }
            "dellayer" if self.doc.layers.len() == 1 => Some("Keep one drawing layer"),
            "redo" | "undo"
                if !(if self.notes.active {
                    self.notes.has_history(a.id == "redo")
                } else {
                    self.doc.has_history(a.id == "redo")
                }) =>
            {
                Some("No more history in this mode")
            }
            "delnote" if self.notes.selected.is_none() => Some("Select an annotation first"),
            "prev" | "left" if n == 0 => Some("Already at the first drawing"),
            "next" | "right" if n + 1 >= count => Some("Already at the last drawing"),
            "remove" if count == 1 => Some("Keep at least one drawing"),
            "gpu" if self.gpu.is_none() => Some("Hardware rendering is off"),
            "cancelio" if self.io.pending() == 0 && self.ws.publish.job.is_none() => {
                Some("No queued work")
            }
            "save" | "as" if !self.saving.is_empty() => Some("Saving artwork…"),
            "wig" if self.drawing_layer().is_none_or(|l| l.shared) => Some("Choose a paint layer"),
            _ => None,
        }
    }
    fn run(&mut self, id: &str, ctx: &Context) {
        let a = cmd(id);
        if let Some(r) = self.reason(a) {
            self.status = r.into();
            return;
        }
        if matches!(id, "brushfiles" | "psdimport" | "psdout") {
            self.exchange_action(id);
            return;
        }
        if id == "cancel" {
            if self.kit.vec_edit.active() {
                self.kit.vec_edit.cancel();
                self.dirty = true;
                return;
            }
            if self.kit.shelf.wheel.take().is_some() {
                self.ws.ctrl.suppress = true;
                return;
            }
            if self.kit.direct.hold.is_some()
                || self.kit.editing()
                || self.kit.drag.is_some()
                || self.kit.direct.changed
                || !self.kit.path.is_empty() && self.kit.p.tool == "selectarea"
            {
                self.cancel_interaction();
                return;
            }
        }
        if id != "cancel"
            && id != "artapply"
            && id != "toolwheel"
            && id != "toolbox"
            && self.kit.editing()
        {
            self.finish_pending();
        }
        if let Some(g) = match id {
            "selectarea" => Some(2),
            "shapes" => Some(1),
            "adjust" => Some(4),
            _ => None,
        } {
            let n = self.ws.prefs.tools.last[g];
            let n = if g == 1
                && (n == 7
                    || !self
                        .ws
                        .prefs
                        .tools
                        .recent
                        .iter()
                        .any(|s| s.starts_with("art1_")))
            {
                1
            } else {
                n
            };
            if self.choose_tool(SHELVES[g][n], g, n, ctx) {
                return;
            }
        }
        if let Some((cat, n)) = shelf_index(a.id) {
            if self.choose_tool(a.id, cat, n, ctx) {
                return;
            }
        }
        if matches!(id, "svgopen" | "svgout" | "colorspace") {
            self.ws.panel = None;
            if let Err(e) = self.vector_file(id) {
                self.status = e;
            }
            return;
        }
        if tool_id(a.id) {
            self.art_command(a.id, ctx);
            ctx.request_repaint();
            return;
        }
        if matches!(id, "brush" | "erase" | "annotate" | "play") || id == "cancel" && self.kit.open
        {
            self.stop_tool();
            if matches!(id, "brushfiles" | "psdimport" | "psdout") {
                self.exchange_action(id);
                return;
            }
            if id == "cancel" {
                return;
            }
        }
        let n = self.doc.selected_frame();
        let step = self.ws.prefs.opt.step;
        if self.ws.focus
            && !matches!(
                id,
                "focus"
                    | "cancel"
                    | "mirror"
                    | "fit"
                    | "in"
                    | "out"
                    | "ccw"
                    | "cw"
                    | "undo"
                    | "redo"
                    | "brush"
                    | "erase"
                    | "sample"
                    | "swap"
                    | "black"
                    | "smaller"
                    | "bigger"
                    | "more"
                    | "less"
                    | "live"
            )
        {
            self.ws.focus = false
        }
        match id {
            "file" => self.switch(File),
            "save" | "as" => self.save_art(id == "as", None),
            "png" | "sequence" => self.export(id == "sequence"),
            "exportwiggle" => self.export_wiggle = !self.export_wiggle,
            "new" => self.request_change(Intent::New),
            "closedoc" => self.request_change(Intent::Close),
            "recent" => self.ws.show_sheet(SheetUi::Recent),
            "open" => match self.choose_art(false) {
                Ok(Some(path)) if ext(&path) == "psd" => self.read_psd(path, false, false),
                Ok(Some(path)) => self.request_change(Intent::Open(path)),
                Ok(None) => (),
                Err(e) => self.file_error(e),
            },
            "cancelio" => {
                self.io.cancel_all();
                if let Some(job) = &self.ws.publish.job {
                    job.state.cancel.store(true, Ordering::Relaxed)
                }
            }
            "undo" | "redo" => self.history(id == "redo"),
            "brush" => {
                self.leave_eraser();
                self.ws.pick = false
            }
            "erase" => self.eraser(),
            "previous" => self.select_preset(self.ws.previous),
            "studio" => self.open_editor(),
            "bookmark" => self.bookmark(),
            "brushcopy" | "brushremove" | "brushimport" | "brushexport" | "setimport"
            | "setexport" => self.book_action(id, ctx),
            "sample" => {
                self.ws.pick = !self.ws.pick;
                self.ws.panel = None
            }
            "smaller" | "bigger" => {
                self.ink.radius =
                    (self.ink.radius + if id == "bigger" { step } else { -step }).clamp(1., 64.);
                self.ws.ctrl.adjusted=Some(Instant::now());
                self.remember()
            }
            "more" | "less" => {
                self.ink.opacity =
                    (self.ink.opacity + if id == "more" { 0.05 } else { -0.05 }).clamp(0.05, 1.);
                self.remember()
            }
            "swap" => std::mem::swap(&mut self.ink.color, &mut self.ws.ctrl.previous),
            "black" => {
                self.ink.color = [0.; 3];
                self.ws.ctrl.previous = [1.; 3];
                self.ws.ctrl.last_color = Some([0.; 3])
            }
            "library" => self.switch(Library),
            "brushes" => self.switch(Brush),
            "color" => self.switch(Color),
            "layers" => self.switch(Layers),
            "wig" => {
                self.leave_eraser();
                self.set_animated_brush(!self.animated_brush)
            }
            "timelapse" => {
                self.ws.replay = Replay::default();
                if self.ws.publish.job.is_none() { self.ws.publish.last.clear() }
                self.ws.show_sheet(SheetUi::Timelapse);
            }
            "paper" => {
                self.finish_pending();
                self.ws.show_sheet(SheetUi::Paper);
            }
            #[cfg(target_os="ios")]
            "photos" => self.quick_picture(ctx),
            #[cfg(not(target_os="ios"))]
            "pictures" => self.quick_picture(ctx),
            "export" => self.open_publish(),
            "rename" | "copylayer" | "dellayer" | "layerup" | "layerdown" | "solo" | "lock"
            | "alpha" | "clip" | "mask" | "dropmask" | "group" | "ungroup" | "merge" | "import"
            | "place" => self.stack_action(id),
            "addlayer" | "background" => {
                let r = if id == "addlayer" {
                    self.doc.add_layer(LayerKind::Raster)
                } else {
                    self.doc.add_background()
                };
                if let Ok(id) = r {
                    self.select(id)
                }
                self.apply(r.map(|_| ()), "Layer added")
            }
            "visibility" => {
                if let Some(visible) = self.drawing_layer().map(|l| l.visible) {
                    let r = self.doc.visibility(self.layer, !visible);
                    self.apply(r, "Layer updated")
                }
            }
            "favorite" => {
                let name = self.ws.book.list[self.ws.index].id.as_str();
                let v = &mut self.ws.prefs.favorites;
                if v.iter().any(|s| s == name) {
                    v.retain(|s| s != name)
                } else {
                    v.push(name.into())
                }
            }
            "swatch" => {
                let col = self.ink.color.map(|v| (v * 255.).round() as u8);
                let v = &mut self.ws.prefs.palette;
                if v.contains(&col) {
                    v.retain(|x| *x != col)
                } else {
                    v.push(col)
                }
            }
            "resetbrush" => {
                self.leave_eraser();
                let p = &self.ws.book.list[self.ws.index];
                self.ws.prefs.settings.remove(&p.id);
                self.ink.radius = p.radius;
                self.ink.opacity = p.opacity;
            }
            "restore" => {
                for item in &mut self.ws.prefs.panels {
                    item.pos = None
                }
                self.ws.prefs.sidebar = None;
                self.ws.pin_reset = true;
            }
            "load" => self.invoke_loadout(ctx),
            "sets" => self.switch(Loadouts),
            "quick" => self.wheel(ctx, false),
            "zoom" => self.switch(View),
            "fit" => self.fit(),
            "mirror" => self.ws.flip = !self.ws.flip,
            "in" | "out" => {
                self.zoom = (self.zoom * if id == "in" { 1.2 } else { 1. / 1.2 }).clamp(0.25, 5.)
            }
            "ccw" | "cw" => {
                self.ws.rot = (self.ws.rot + if id == "cw" { 15. } else { -15. } + 180.)
                    .rem_euclid(360.)
                    - 180.
            }
            "focus" => {
                self.ws.focus = !self.ws.focus;
                self.ws.panel = None;
                self.ws.wheel = None
            }
            "annotate" => self.annotate(),
            "visible" => {
                self.notes.cancel();
                self.notes.visible = !self.notes.visible
            }
            "pen" | "rub" | "line" | "arrow" | "angle" | "distance" => self.notes.tool(
                match id {
                    "line" => Kind::Line,
                    "arrow" => Kind::Arrow,
                    "angle" => Kind::Angle,
                    "distance" => Kind::Distance,
                    _ => Kind::Pen,
                },
                id == "rub",
            ),
            "delnote" => self.notes.clear(false),
            "thin" | "thick" => {
                self.notes.thickness =
                    (self.notes.thickness + if id == "thin" { -0.5 } else { 0.5 }).clamp(0.5, 20.)
            }
            "measure" => self.switch(Measure),
            "guides" => {
                self.notes.guides = !self.notes.guides;
                self.notes.cancel()
            }
            "live" => {
                self.live_wiggle = !self.live_wiggle;
                self.dirty = true
            }
            "timeline" => self.ws.timeline = !self.ws.timeline,
            "timing" => self.switch(Timing),
            "play" => self.toggle_play(),
            "prev" => self.choose_frame(n - 1),
            "next" => self.choose_frame(n + 1),
            "create" | "duplicate" => self.timeline_action(|d| d.add_frame(id == "duplicate")),
            "remove" => self.timeline_action(Document::delete_frame),
            "left" => self.timeline_action(|d| d.move_frame(n - 1)),
            "right" => self.timeline_action(|d| d.move_frame(n + 1)),
            "onion" => self.onion = !self.onion,
            "command" => self.ws.show_sheet(SheetUi::Commands),
            "keys" => self.ws.show_sheet(SheetUi::Guide),
            "edit" => self.ws.show_sheet(SheetUi::Editor),
            "settings" | "appearance" | "access" | "radial" => {
                self.ws.ctrl.page = match id {
                    "appearance" => 1,
                    "access" => 5,
                    "radial" => 6,
                    _ => 0,
                };
                self.ws.show_sheet(SheetUi::Settings)
            }
            "gpu" => self.reset_gpu(),
            "cancel" => {
                if self.ws.wheel.take().is_none() && self.ws.panel.take().is_none() {
                    if self.ws.pick {
                        self.ws.pick = false
                    } else if self.notes.active {
                        if self.notes.temporary() {
                            self.notes.cancel()
                        } else {
                            self.annotate()
                        }
                    } else if self.ws.focus {
                        self.ws.focus = false
                    } else if !self.ws.prefs.pin {
                        self.ws.sidebar = false
                    }
                }
                self.cancel_note()
            }
            "pan" | "pick" => {}
            _ => unreachable!(),
        }
        ctx.request_repaint();
    }
    fn action_button(&mut self, ui: &mut Ui, id: &str) {
        let a = cmd(id);
        let r = self.reason(a);
        let hint = match id {
            "new" if phone_layout() => "New".to_owned(),
            "open" if phone_layout() => "Open".to_owned(),
            _ => self.ws.hint(id),
        };
        if ui
            .add_enabled(r.is_none(), Button::new(&hint))
            .on_disabled_hover_text(r.unwrap_or_default())
            .on_hover_text(a.detail)
            .clicked()
        {
            self.ws.close_sheet();
            self.run(id, ui.ctx())
        }
    }
    pub(super) fn keys_input(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        let h = &mut self.ws.ctrl;
        h.pan = false;
        h.pick = false;
        h.suppress = false;
        if !raw.focused
            || raw
                .events
                .iter()
                .any(|e| matches!(e, Event::WindowFocused(false)))
        {
            if !self.pointer.is_empty() {
                self.pointer.clear();
                self.dirty = true
            }
            self.notes.cancel();
            self.ws.pick = false;
            self.ws.wheel = None;
            self.kit.shelf.wheel = None;
            if self.kit.drag.is_some() || self.kit.direct.guide_drag.is_some() {
                self.cancel_interaction();
            }
            let h = &mut self.ws.ctrl;
            h.capture = false;
            h.suppress = true;
            return;
        }
        if self.kit.shelf.wheel.is_some() {
            let mut key = None;
            raw.events.retain(|e| match e {
                Event::Key {
                    key: k,
                    pressed: true,
                    ..
                } => {
                    key = Some(*k);
                    false
                }
                Event::Text(_) => false,
                _ => true,
            });
            if let Some(key) = key {
                self.wheel_key(ctx, key);
            }
            return;
        }
        let popup = egui::Popup::is_any_open(ctx);
        let text = ctx.text_edit_focused();
        let focus = ctx.memory(|m| m.focused()).is_some();
        let note = self.notes.active;
        let keys = &self.ws.prefs.opt.keys;
        if h.capture {
            raw.events.retain(|e| {
                if let Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = e
                {
                    if *key == Key::Escape {
                        h.capture = false;
                        h.notice.clear()
                    } else if !matches!(
                        key,
                        Key::ShiftLeft
                            | Key::ShiftRight
                            | Key::AltLeft
                            | Key::AltRight
                            | Key::ControlLeft
                            | Key::ControlRight
                            | Key::SuperLeft
                            | Key::SuperRight
                    ) {
                        let a = cmd(&h.selected);
                        let s = chord(*key, *modifiers);
                        if valid_key(&s) {
                            let mut v = keys.keys(a);
                            if !v.contains(&s) {
                                v.push(s)
                            }
                            h.conflict = Some(v);
                            h.capture = false;
                        } else {
                            h.notice = "Reserved key. Try another combination.".into()
                        }
                    }
                }
                !matches!(e, Event::Key { .. } | Event::Text(_))
            });
            return;
        }
        if text
            && self.kit.open
            && !popup
            && h.sheet.is_none()
            && raw.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            })
        {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            self.cancel_interaction();
            raw.events.retain(|e| {
                !matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        ..
                    }
                )
            });
            return;
        }
        if h.sheet.is_some() || popup || text {
            return;
        }
        let mut list = vec![];
        let mut clipboard = None;
        raw.events.retain(|e| {
            let binding = match e {
                Event::Copy => Some("Ctrl+C"),
                Event::Cut => Some("Ctrl+X"),
                Event::Paste(_) => Some("Ctrl+V"),
                _ => None,
            };
            if let Some(key) = binding
                && let Some(a) = keys.lookup(key, note)
            {
                clipboard = Some(a.id);
                return false;
            }
            if let Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = e
            {
                if modifiers.mac_cmd || modifiers.ctrl && modifiers.alt {
                    return true;
                }
                let mut k = *key;
                if matches!(physical_key, Some(Key::OpenBracket | Key::CloseBracket))
                    && modifiers.shift
                {
                    k = physical_key.unwrap()
                }
                if matches!(
                    k,
                    Key::Tab
                        | Key::Space
                        | Key::Enter
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::ArrowLeft
                        | Key::ArrowRight
                ) && focus
                    && !h.canvas
                {
                    return true;
                }
                let s = chord(k, *modifiers);
                if let Some(a) = keys.lookup(&s, note) {
                    if a.mode == "hold" {
                        return true;
                    }
                    if !repeat || a.mode == "repeat" {
                        list.push(a.id)
                    }
                    return false;
                }
            }
            true
        });
        if let Some(id) = clipboard
            && list.is_empty()
        {
            list.push(id)
        }
        if !list.is_empty() {
            raw.events.retain(|e| !matches!(e, Event::Text(_)))
        }
        for id in list {
            if self.ws.ctrl.sheet.is_some() {
                break;
            }
            if id=="cancel" && self.ws.ctrl.scrub.is_some(){
                self.cancel_scrub();
                continue
            }
            if id=="cancel" && self.ws.panel==Some(File){
                self.ws.panel=None;
                self.ws.ctrl.suppress=true;
                continue
            }
            if id == "cancel" && !self.pointer.is_empty() {
                self.pointer.clear();
                self.dirty = true;
                self.ws.ctrl.suppress = true;
            } else if self.pending_paint.is_none() && self.pointer.is_empty() {
                self.run(id, ctx)
            }
        }
    }
    fn held_tools(&mut self, ctx: &Context) {
        let h = &mut self.ws.ctrl;
        h.pan = false;
        h.pick = false;
        if h.suppress
            || h.sheet.is_some()
            || egui::Popup::is_any_open(ctx)
            || !self.pointer.is_empty()
        {
            return;
        }
        let o = &self.ws.prefs.opt;
        let focus = ctx.memory(|m| m.focused()).is_some();
        let text = ctx.text_edit_focused();
        ctx.input(|i| {
            if !i.focused {
                return;
            }
            for (idx, b) in [
                egui::PointerButton::Secondary,
                egui::PointerButton::Middle,
                egui::PointerButton::Extra1,
                egui::PointerButton::Extra2,
            ]
            .into_iter()
            .enumerate()
            {
                if i.pointer.button_down(b) {
                    h.pan |= o.buttons[idx] == "pan";
                    h.pick |= o.buttons[idx] == "pick" && !self.notes.active;
                }
            }
            if focus && !h.canvas && !text {
                return;
            }
            for id in ["pan", "pick"] {
                if id == "pick" && self.notes.active {
                    continue;
                }
                for s in o.keys.keys(cmd(id)) {
                    if text && s != "Alt" && s != "Space" {
                        continue;
                    }
                    let down = if s == "Alt" {
                        i.modifiers.alt && !i.modifiers.ctrl && !i.modifiers.shift
                    } else {
                        Key::from_name(s.rsplit('+').next().unwrap())
                            .is_some_and(|k| i.key_down(k) && chord(k, i.modifiers) == s)
                    };
                    if down {
                        if id == "pan" {
                            h.pan = true
                        } else {
                            h.pick = true
                        }
                    }
                }
            }
        });
    }
}

impl App {
    pub(super) fn navigation(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &egui::Response,
        blocked: bool,
    ) -> bool {
        let ctx = ui.ctx();
        if self.brush_gesture(ui, response.hovered() && !blocked){return true;}
        let mut panning = self.ws.ctrl.pan;
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.ws.ctrl.canvas =
                !blocked && ctx.pointer_interact_pos().is_some_and(|p| rect.contains(p))
        }
        if !blocked && response.hovered() && self.pointer.is_empty() {
            for (idx, b) in [
                egui::PointerButton::Secondary,
                egui::PointerButton::Middle,
                egui::PointerButton::Extra1,
                egui::PointerButton::Extra2,
            ]
            .into_iter()
            .enumerate()
            {
                let id = self.ws.prefs.opt.buttons[idx].clone();
                if !id.is_empty() && ctx.input(|i| i.pointer.button_pressed(b)) {
                    if id == "pick" && !self.notes.active {
                        self.ws.ctrl.pick = true
                    } else if id != "pan" {
                        self.run(&id, ctx);
                        panning = true
                    }
                }
            }
            let (scroll, shift) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y + i.smooth_scroll_delta.x,
                    i.modifiers.shift,
                )
            });
            let o = &self.ws.prefs.opt;
            let scroll = scroll * o.sensitivity;
            if shift && o.rotate {
                self.ws.rot = (self.ws.rot + scroll * 0.15).clamp(-180., 180.)
            } else if !shift && o.wheel && scroll != 0. {
                let old = self.zoom;
                self.zoom = (old * (scroll * 0.0025).exp()).clamp(0.25, 5.);
                let delta = ctx.pointer_hover_pos().unwrap_or(rect.center()) - rect.center();
                self.pan = delta - (delta - self.pan) * (self.zoom / old);
            }
        }
        if !blocked && panning && self.ws.ctrl.canvas && ui.input(|i| i.pointer.any_down()) {
            self.pan += ui.input(|i| i.pointer.delta())
        }
        panning
    }
}
include!("document_menu.rs");
