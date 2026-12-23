/** The name a section has everywhere in the designer: the element with its headline, its own text, or what kind of section it is; never its ID. */
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { useCinematicLabel } from "../cinematic/cinematic-i18n";
import type { Block } from "../model";
import { blockWord } from "../site-parts";
import { useDesignText } from "./design-i18n";
import { useWysiwygText } from "./wysiwyg-i18n";

export type SectionName = (block: Block) => string;
export function useSectionName(): SectionName {
  const cinematic = useCinematicLabel(),
    t = useDesignText(),
    w = useWysiwygText(),
    { language, mainLocale } = useContentLanguage();
  return (block) =>
    cinematic(block.part, (map) => contentText(map, language, mainLocale)) ||
    contentText(block.text, language, mainLocale).trim() ||
    (block.kind === "columns" ? w("columnsKind") : t(blockWord(block)));
}
