#target photoshop
(function () {
    var root = File($.fileName).parent.parent;
    var documents = new Folder(root + "/target/dual-app/documents");
    var project = new Folder(documents + "/native-links");
    var report = new File(project + "/photoshop-status.txt");
    var home = new Folder(root + "/dist/ImportExport-PhotoCraft");
    $.evalFile(new File(home + "/ImportExport-PhotoCraft.jsxinc"));
    var plugin = importExportPhotoCraft(home);
    var s = stringIDToTypeID;
    var assets = [
        {suffix:"PSD", path:"assets/Logo%20100%25.psd", bounds:[20,26,84,74], first:[23,203,242], ps:[224,90,43], last:[20,191,129]},
        {suffix:"PSB", path:"assets/\u7d20\u6750.psb", bounds:[125,58,189,106], first:[191,57,196], ps:[243,191,44], last:[27,181,221]}
    ];
    var parent, child, status;
    var previousDialogs = app.displayDialogs;

    function linkedLayer(asset, folder) {
        var layer = parent.artLayers.getByName("Native " + asset.suffix);
        if (layer.kind !== LayerKind.SMARTOBJECT) throw Error(asset.suffix + " was rasterized");
        var ref = new ActionReference();
        ref.putProperty(s("property"), s("smartObject"));
        ref.putIdentifier(s("layer"), layer.id);
        var smart = executeActionGet(ref).getObjectValue(s("smartObject"));
        var file = new File(folder.absoluteURI + "/" + asset.path);
        if (!smart.hasKey(s("linked")) || !smart.getBoolean(s("linked")) ||
            !smart.hasKey(s("link")) || smart.getPath(s("link")).fsName !== file.fsName) {
            throw Error(asset.suffix + " does not link to " + file.fsName);
        }
        if (smart.hasKey(s("linkMissing")) && smart.getBoolean(s("linkMissing"))) throw Error("Missing " + asset.suffix);
        var bounds = layer.bounds;
        for (var i = 0; i < 4; i++) {
            if (Math.abs(bounds[i].as("px") - asset.bounds[i]) > 1) throw Error(asset.suffix + " placement moved");
        }
        parent.activeLayer = layer;
        return {layer:layer, file:file, modified:smart.hasKey(s("linkChanged")) && smart.getBoolean(s("linkChanged"))};
    }

    function sample(layer, expected) {
        var b = layer.bounds;
        var x = UnitValue((b[0].as("px") + b[2].as("px")) / 2, "px");
        var y = UnitValue((b[1].as("px") + b[3].as("px")) / 2, "px");
        var picker = parent.colorSamplers.add([x,y]);
        var rgb = picker.color.rgb;
        var actual = [rgb.red, rgb.green, rgb.blue];
        picker.remove();
        for (var i=0; i<3; i++) {
            if (Math.abs(actual[i] - expected[i]) > 5) {
                throw Error(layer.name + " expected " + expected + " but displayed " + actual);
            }
        }
    }

    function editSource(asset, folder, verify) {
        var link = linkedLayer(asset, folder);
        sample(link.layer, verify ? asset.last : asset.first);
        executeAction(s("placedLayerEditContents"), new ActionDescriptor(), DialogModes.NO);
        child = app.activeDocument;
        if (child.id === parent.id || child.fullName.fsName !== link.file.fsName) throw Error("Wrong source opened");
        var name = "PhotoCraft " + (verify ? "Return " : "First ") + asset.suffix;
        var original = child.artLayers.getByName(name);
        if (Math.abs(original.opacity - 61) > 1) throw Error("PhotoCraft opacity was lost");
        child.artLayers.getByName(name + " color");
        if (!verify) {
            original.name = "Photoshop " + asset.suffix + " child";
            original.opacity = 73;
            var mark = child.artLayers.add();
            mark.name = "Photoshop " + asset.suffix + " color";
            var color = new SolidColor();
            color.rgb.red = asset.ps[0];
            color.rgb.green = asset.ps[1];
            color.rgb.blue = asset.ps[2];
            child.selection.selectAll();
            child.selection.fill(color);
            child.selection.deselect();
            child.save();
        }
        child.close(SaveOptions.DONOTSAVECHANGES);
        child = null;
        app.activeDocument = parent;
        if (!verify) {
            link = linkedLayer(asset, folder);
            if (link.modified) executeAction(s("placedLayerUpdateModified"), new ActionDescriptor(), DialogModes.NO);
            sample(link.layer, asset.ps);
        }
    }

    function phase() {
        var file = new File(project + "/phase.txt");
        if (!file.open("r")) throw Error("Missing test phase");
        try { return file.read().replace(/\s+$/, ""); }
        finally { file.close(); }
    }

    function openParent(file) {
        var result = plugin.read(file, false);
        if (result.warnings) warnings.push(result.warnings);
        return result.document;
    }

    var warnings = [];
    try {
        app.displayDialogs = DialogModes.NO;
        var verify = phase() === "verify";
        var folder = verify ? new Folder(documents + "/native-links-moved") : project;
        if (!verify) {
            parent = openParent(new File(folder + "/absolute.pcraft"));
            for (var i=0; i<assets.length; i++) linkedLayer(assets[i], folder);
            parent.close(SaveOptions.DONOTSAVECHANGES);
            parent = null;
        }
        parent = openParent(new File(folder + (verify ? "/pc-return.pcraft" : "/pc-edited.pcraft")));
        for (var i=0; i<assets.length; i++) editSource(assets[i], folder, verify);
        plugin.write(new File(folder + (verify ? "/ps-final.pcraft" : "/ps-edited.pcraft")), true, false, true);
        status = "PASS " + (verify ? "VERIFY " : "EDIT ") + app.version + "\nPSD and PSB source paths, editable layers and parent colors matched.";
    } catch (error) {
        status = "FAIL line " + error.line + " " + error + "\n" + warnings.join("\n");
    } finally {
        if (child && (!parent || child.id !== parent.id)) child.close(SaveOptions.DONOTSAVECHANGES);
        if (parent) parent.close(SaveOptions.DONOTSAVECHANGES);
        app.displayDialogs = previousDialogs;
        if (report.open("w")) {
            report.encoding = "UTF-8";
            report.writeln(status);
            report.close();
        }
    }
    return status;
}());
