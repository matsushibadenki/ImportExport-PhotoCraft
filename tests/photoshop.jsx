#target photoshop
function photoshopCheck() {
    var root = File($.fileName).parent.parent;
    var home = new Folder(root + "/dist/ImportExport-PhotoCraft");
    $.evalFile(new File(home + "/ImportExport-PhotoCraft.jsxinc"));
    var plugin = importExportPhotoCraft(home);
    var work = new Folder(root + "/target/ps-check-" + new Date().getTime());
    if (!work.create()) throw Error("temp");
    var source, reopened, flat, sample, check16, notes = [];
    var startCount = app.documents.length, dialogs = app.displayDialogs;
    function check(condition, reason) { if (!condition) throw Error(reason); }
    try {
        app.documents.add(UnitValue(319,"px"), UnitValue(177,"px"), 144, "Check", NewDocumentMode.RGB, DocumentFill.TRANSPARENT);
        source = app.activeDocument;
        var red = new SolidColor();
        red.rgb.hexValue = "DE4422";
        source.activeLayer.name = "赤・红色";
        source.selection.select([[11,13],[110,13],[110,80],[11,80]]);
        source.selection.fill(red);
        source.selection.deselect();
        var top = source.artLayers.add();
        top.name = "非表示";
        source.selection.selectAll();
        source.selection.fill(red);
        source.selection.deselect();
        top.opacity = 60;
        top.blendMode = BlendMode.MULTIPLY;
        top.visible = false;
        var file = new File(work + "/日本語 中文 %25.pcraft");
        notes.push(plugin.write(file, false, false));
        check(file.exists && app.activeDocument.id === source.id && source.name === "Check", "Export mutated source");
        var loaded = plugin.read(file, false);
        reopened = loaded.document;
        notes.push(loaded.warnings);
        check(reopened.width.as("px") === 319 && reopened.height.as("px") === 177, "Size");
        check(Math.abs(reopened.resolution - 144) < 0.1, "Resolution " + reopened.resolution);
        check(reopened.layers.length === 2, "Layer count " + reopened.layers.length);
        check(reopened.layers[1].name === "赤・红色", "Name " + reopened.layers[1].name);
        check(reopened.layers[0].visible === false, "Visibility");
        check(Math.abs(reopened.layers[0].opacity - 60) < 1, "Opacity " + reopened.layers[0].opacity);
        check(reopened.layers[0].blendMode === BlendMode.MULTIPLY, "Blend");
        check(reopened.layers[1].bounds[0].as("px") === 11, "Transparency");
        check(reopened.colorProfileName === source.colorProfileName, "ICC");
        notes.push(plugin.write(new File(work + "/second.pcraft"), false, false));
        flat = plugin.read(file, true).document;
        check(flat.layers.length === 1, "Merged read");
        notes.push(plugin.write(new File(work + "/flat.pcraft"), false, true));
        sample = plugin.read(new File(home + "/Orbit.pcraft"), false).document;
        function verify16(doc) {
            check(doc.bitsPerChannel === BitsPerChannelType.SIXTEEN, "Depth " + doc.bitsPerChannel);
            check(doc.colorProfileName.indexOf("P3") >= 0, "Display P3 " + doc.colorProfileName);
            check(doc.layerSets.length === 1, "Group count");
            check(doc.layerSets[0].layers.length === 4, "Group contents");
            check(doc.layerSets[0].layers[0].name === "卫星", "Group order");
            check(!doc.layers[1].visible, "Hidden background");
        }
        verify16(sample);
        var file16 = new File(work + "/16.pcraft");
        notes.push(plugin.write(file16, false, false));
        check16 = plugin.read(file16, false).document;
        verify16(check16);
        check(app.displayDialogs === dialogs, "Dialog mode");
    } catch (e) {
        return "FAIL line " + e.line + " " + e + " " + e.fileName + " " + work.fsName;
    } finally {
        if (check16) check16.close(SaveOptions.DONOTSAVECHANGES);
        if (sample) sample.close(SaveOptions.DONOTSAVECHANGES);
        if (flat) flat.close(SaveOptions.DONOTSAVECHANGES);
        if (reopened) reopened.close(SaveOptions.DONOTSAVECHANGES);
        if (source) source.close(SaveOptions.DONOTSAVECHANGES);
    }
    check(app.documents.length === startCount, "Document leak");
    return "PASS " + app.version + " " + work.fsName + " " + notes.join(" / ");
}
var status;
try { status = photoshopCheck(); } catch (err) { status = "FAIL " + err + " " + err.line; }
var report = new File(File($.fileName).parent.parent + "/target/photoshop-result.txt");
report.encoding = "UTF-8";
if (report.open("w")) { report.writeln(status); report.close(); }
status;

