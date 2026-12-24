/*
<javascriptresource>
    <name>ImportExport-PhotoCraft</name>
    <category>script</category>
    <eventid>907fc273-9092-4a61-8ee9-0a781b6e406d</eventid>
</javascriptresource>
*/
#target photoshop
#include "ImportExport-PhotoCraft.jsxinc"
try {
    importExportPhotoCraft(File($.fileName).parent).show();
} catch (e) {
    if (e.number !== 8007) alert(e.message || String(e), "ImportExport-PhotoCraft", true);
}
