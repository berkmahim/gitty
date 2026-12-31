import DOMPurify from 'dompurify'
import { marked } from 'marked'

/** Pull request text comes from other people: sanitise it, and never let it style or script the app. */
export const markdown = (s: string) =>
  DOMPurify.sanitize(marked.parse(s || '', { async: false, gfm: true, breaks: true }), { FORBID_TAGS: ['style', 'form', 'input', 'button', 'iframe', 'video', 'audio'], FORBID_ATTR: ['style', 'class', 'id'] })
