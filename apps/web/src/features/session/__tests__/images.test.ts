import { describe, expect, it } from "vitest";
import type { ModelCatalog, ModelDetails } from "@/api/types";
import { imageProblem, imagesUnsupported, MAX_IMAGE_BYTES, readImage } from "../images";

const source = { kind: "catalog" as const, name: "test", date: null };

function catalog(images: boolean | null): ModelCatalog {
  const details: ModelDetails = {
    context_window: null,
    max_output: null,
    input_price: null,
    output_price: null,
    cache_read_price: null,
    cache_write_price: null,
    tools: null,
    images: images === null ? null : { value: images, source },
    reasoning: null,
  };
  return {
    providers: [
      { id: "p", name: "P", models: [{ id: "m", name: "Model M", efforts: [], details }] },
    ],
    default: null,
  } as unknown as ModelCatalog;
}

const model = { provider: "p", model: "m", effort: "high" as const };

describe("imageProblem", () => {
  it("accepts the formats models read, up to the size limit", () => {
    for (const type of ["image/png", "image/jpeg", "image/gif", "image/webp"]) {
      expect(imageProblem({ name: "a", type, size: 10 })).toBeNull();
    }
    expect(imageProblem({ name: "a.png", type: "image/png", size: MAX_IMAGE_BYTES })).toBeNull();
  });

  it("says why an image cannot be sent, by name", () => {
    expect(imageProblem({ name: "photo.heic", type: "image/heic", size: 10 })).toBe(
      "photo.heic cannot be sent: models read PNG, JPEG, GIF and WebP images.",
    );
    expect(imageProblem({ name: "notes.pdf", type: "application/pdf", size: 10 })).toMatch(
      /^notes\.pdf cannot be sent/,
    );
    expect(imageProblem({ name: "big.png", type: "image/png", size: 6 * 1024 * 1024 })).toBe(
      "big.png is too large to send (6.0 MB); images can be at most 5.0 MB.",
    );
    expect(imageProblem({ name: "e.png", type: "image/png", size: 0 })).toMatch(/empty/);
  });
});

describe("imagesUnsupported", () => {
  it("names a model known not to read images", () => {
    expect(imagesUnsupported(model, catalog(false))).toBe(
      "Model M cannot read images; choose a model that can.",
    );
  });

  it("allows a model that reads images or whose support is unknown", () => {
    expect(imagesUnsupported(model, catalog(true))).toBeNull();
    expect(imagesUnsupported(model, catalog(null))).toBeNull();
    expect(imagesUnsupported(null, catalog(false))).toBeNull();
    expect(imagesUnsupported(model, null)).toBeNull();
  });
});

describe("readImage", () => {
  it("reads a file into base64 data and a thumbnail URL", async () => {
    const file = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], "shot.png", {
      type: "image/png",
    });
    const image = await readImage(file);
    expect(image.attachment).toEqual({
      name: "shot.png",
      media_type: "image/png",
      data: "iVBORw==",
    });
    expect(image.url).toBe("data:image/png;base64,iVBORw==");
  });
});
