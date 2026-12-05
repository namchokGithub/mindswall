import assert from "node:assert/strict";
import test from "node:test";
import { isSameWallpaper, type Favorite } from "../src/useFavorites.ts";

const favorite = (path: string, combined?: string[]): Favorite => ({ id: "1", path, combined, added: 0, wallpaper: path, available: true });

test("favorites match the same images, ignoring letter case", () => {
  assert.ok(isSameWallpaper(favorite("C:\\A\\one.jpg"), "c:\\a\\ONE.jpg"));
  assert.ok(!isSameWallpaper(favorite("C:\\A\\one.jpg"), "C:\\A\\one.jpg", ["two.jpg"]));
  assert.ok(isSameWallpaper(favorite("one.jpg", ["two.jpg"]), "one.jpg", ["TWO.jpg"]));
  assert.ok(!isSameWallpaper(favorite("one.jpg", ["two.jpg", "three.jpg"]), "one.jpg", ["three.jpg", "two.jpg"]));
});
