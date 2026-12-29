const fs = require("node:fs")
const vm = require("node:vm")
const assert = require("node:assert/strict")
const find = vm.runInNewContext(fs.readFileSync(__dirname+"/music/contents/ui/search.js","utf8")+"\nmatches")
const songs = [
    {title:"In Violet", artist:"Amber", album:"Northern Sky"},
    {title:"Violet Hours", artist:"AMBER", album:"Northern Sky"},
    {title:"Elsewhere", artist:"Violet", album:"Light"}
]
assert.deepEqual([...find(songs," VIO ")], ["Violet Hours","Violet","In Violet"])
assert.deepEqual([...find(songs,"amber")], ["Amber"])
assert.deepEqual([...find(songs,"sky")], ["Northern Sky"])
assert.equal(find(songs,"  ").length,0)
assert.equal(find(songs,"missing").length,0)
const preview = vm.runInNewContext(fs.readFileSync(__dirname+"/music/contents/ui/search.js","utf8")+"\npreview")
assert.equal(preview("vio", "Violet Hours"), "let Hours")
assert.equal(preview("sky", "Northern Sky"), "  →  Northern Sky")
assert.equal(preview("Violet", "Violet"), "")
assert.equal(preview("unmatched", ""), "")
