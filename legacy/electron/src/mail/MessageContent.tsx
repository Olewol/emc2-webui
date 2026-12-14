import { Notice } from "../ui/Toasts";
import type { Api } from "../api";
import { useContext, useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { imageSource, type Mail, type MailImage, type MailAttachment } from "../../shared/types";
import { privateMailLink, needsEmbeddedContentRecovery, parsePlainTextQuotes, likelyTrackingImage, trackingImageSources, type PlainTextBlock } from "../../shared/mail-content";
import { redactPrivateText } from "../privacy";
import { PrivacyContext, Redact } from "../ui/Privacy";
import { RemoteImagesContext } from "../ui/RemoteImages";
import { Attachments } from "./Attachments";
import { FormattedMail, rendersFormatted } from "./FormattedMail";
import { useRemoteImage } from "./remote-image";

export function MessageBody({ text }: { text: string }) {
  const { on, names } = useContext(PrivacyContext);
  const parts: ReactNode[] = [];
  let last = 0;
  for (const match of text.matchAll(/\bhttps?:\/\/[^\s<>"'“”‘’]+/gi)) {
    if (match.index > 0 && /[\w:/]/.test(text[match.index - 1])) continue;
    let url = match[0];
    // Keep balanced URL delimiters, but leave prose wrappers outside the link.
    let parentheses = url.split(")").length - url.split("(").length;
    let brackets = url.split("]").length - url.split("[").length;
    while (
      /[.,;:!?]$/.test(url) ||
      (url.endsWith(")") && parentheses > 0) ||
      (url.endsWith("]") && brackets > 0)
    ) {
      if (url.endsWith(")")) parentheses--;
      else if (url.endsWith("]")) brackets--;
      url = url.slice(0, -1);
    }
    try {
      const parsed = new URL(url);
      if (!parsed.hostname || /\\|%(?![\da-f]{2})/i.test(url)) continue;
    } catch {
      continue;
    }
    parts.push(<Redact key={`text-${match.index}`} text={text.slice(last, match.index)} />);
    const privateLink = on && privateMailLink(url, (value) => redactPrivateText(value, names));
    parts.push(privateLink ? (
      <span key={match.index}>Private link hidden</span>
    ) : (
      <a key={match.index} href={url} target="_blank" rel="noopener noreferrer" referrerPolicy="no-referrer">{url}</a>
    ));
    last = match.index + url.length;
  }
  parts.push(<Redact key="tail" text={text.slice(last)} />);
  return <>{parts}</>;
}
function PlainBlocks({ blocks }: { blocks: readonly PlainTextBlock[] }) {
  return <>{blocks.map((block, index) => block.kind === "text"
    ? <p key={index}><MessageBody text={block.text} /></p>
    : <blockquote key={index}><PlainBlocks blocks={block.blocks} /></blockquote>)}</>;
}
export function MessageText({ text }: { text: string }) {
  const { blocks, history } = useMemo(() => parsePlainTextQuotes(text), [text]);
  const [open, setOpen] = useState(false);
  const region = useId();
  return <>
    <PlainBlocks blocks={blocks} />
    {history.length > 0 && <>
      <button type="button" className="link quoted-toggle" aria-expanded={open} aria-controls={region}
        onClick={() => setOpen(current => !current)}>
        {open ? "Hide quoted text" : "Show quoted text"}
      </button>
      <div id={region} className="quoted-history">{open && <PlainBlocks blocks={history} />}</div>
    </>}
  </>;
}
function ReaderImage({ mailId, image, index }: { mailId: string; image: MailImage; index: number }) {
  const { on, names } = useContext(PrivacyContext);
  const [loaded, setLoaded] = useState(false);
  const remote = useRemoteImage(mailId, image.src);
  const status = remote.failed ? "error" : loaded ? "loaded" : "loading";
  // Provider metadata may end mid-token at its 500-unit limit.
  const description = on && image.alt.length >= 500 ? `Image ${index + 1}` : image.alt;
  const privateSource = on && privateMailLink(image.src, (value) => redactPrivateText(value, names));
  return <figure>
    {!privateSource && status !== "error" && !remote.retrying && <img
      src={remote.src}
      alt={on ? redactPrivateText(description, names) : description}
      referrerPolicy="no-referrer"
      decoding="async"
      onLoad={() => setLoaded(true)}
      onError={remote.onError}
    />}
    <figcaption>
      {privateSource ? "Image unavailable while personal information is hidden." :
        status === "loading" ? `Loading image ${index + 1}…` :
        status === "error" ? `Image ${index + 1} could not be loaded.` :
        <Redact text={description || `Image ${index + 1}`} />}
    </figcaption>
  </figure>;
}
export type ContentResult = { html: string | null; images?: MailImage[]; attachments?: MailAttachment[] };
type ImageProps = {
  api?: Api;
  mail: Pick<Mail, "id" | "images"> & Partial<Pick<Mail, "accountId" | "html" | "body" | "attachments" | "bodyUnavailable">> & { contentVersion?: string };
  loadImages: (id: string) => Promise<{ images: MailImage[] }>;
  loadContent?: (id: string) => Promise<ContentResult>;
  body?: boolean;
  /* Draws the body on the dark scheme's light paper surface. */
  paper?: boolean;
};
export function MessageImages(props: ImageProps) {
  return <ImageConsent key={JSON.stringify([props.mail.accountId, props.mail.id, props.mail.contentVersion])} {...props} />;
}
export function ReaderContent(props: ImageProps) {
  return <ImageConsent key={JSON.stringify([props.mail.accountId, props.mail.id, props.mail.contentVersion])} {...props} body />;
}
// Loads message images while the toolbar preference allows them. A new
// opening (a new key) starts fresh; turning the preference off blocks images
// again and cancels a pending load.
function ImageConsent({ mail, loadImages, loadContent, body, api, paper }: ImageProps) {
  const { on: privacy, names } = useContext(PrivacyContext);
  const imagesOn = useContext(RemoteImagesContext);
  const [status, setStatus] = useState("blocked");
  const [images, setImages] = useState<MailImage[]>([]);
  const [revealTrackers, setRevealTrackers] = useState(false);
  const [content, setContent] = useState<ContentResult>({ html: mail.html ?? null, images: mail.images, attachments: mail.attachments });
  const [contentStatus, setContentStatus] = useState((mail.html === undefined || mail.attachments === undefined || needsEmbeddedContentRecovery(mail)) && loadContent ? "loading" : "ready");
  const active = useRef(true);
  const imageRequest = useRef(0);
  const contentRequest = useRef(0);
  const region = useId();
  const canRevealTrackers = imagesOn && !privacy;
  const trackersRevealed = canRevealTrackers && revealTrackers;
  useEffect(() => { if (!canRevealTrackers) setRevealTrackers(false); }, [canRevealTrackers]);
  useEffect(() => {
    active.current = true;
    return () => { active.current = false; imageRequest.current++; contentRequest.current++; };
  }, []);
  const recoverContent = async () => {
    if (!loadContent) return;
    const request = ++contentRequest.current;
    setContentStatus("loading");
    try {
      const result = await loadContent(mail.id);
      if (active.current && request === contentRequest.current) { setContent(result); setContentStatus("ready"); }
    } catch {
      if (active.current && request === contentRequest.current) setContentStatus("error");
    }
  };
  useEffect(() => {
    if ((mail.html === undefined || mail.attachments === undefined || needsEmbeddedContentRecovery(mail)) && loadContent) void recoverContent();
  }, []);
  const show = async () => {
    const request = ++imageRequest.current;
    setStatus("loading");
    try {
      const result = content.images ?? mail.images ?? (await loadImages(mail.id)).images;
      if (!active.current || request !== imageRequest.current) return;
      setImages(result.flatMap((image) => {
        const src = imageSource(image.src);
        return src ? [{ ...image, src }] : [];
      }));
      setStatus("shown");
    } catch {
      if (active.current && request === imageRequest.current) setStatus("error");
    }
  };
  const htmlKnown = mail.html !== undefined || Boolean(loadContent && contentStatus === "ready");
  // Empty extracted metadata cannot rule out images still present in formatted HTML.
  const noImages = contentStatus === "ready" && htmlKnown &&
    (content.images ?? mail.images)?.length === 0 && !/<img\b/i.test(content.html || "");
  const knownImages = content.images ?? mail.images;
  // Formatted mail renders its own images. The separate gallery serves plain
  // text, the image-only view and HTML the formatter rejects (which falls back
  // to plain text), so only those may ask the provider for image metadata;
  // formatted mail uses metadata it already has.
  const htmlTrackers = useMemo(() => trackingImageSources(content.html), [content.html]);
  const blockedHtmlTrackers = trackersRevealed ? undefined : htmlTrackers;
  const formattedHtml = useMemo(() => !!content.html && rendersFormatted(content.html, content.attachments, blockedHtmlTrackers),
    [content.html, content.attachments, blockedHtmlTrackers]);
  const needsGallery = !body || !formattedHtml;
  // Older caches kept only the URL and alt text, including images inside discarded markup.
  const galleryTrackers = useMemo(() => images.length > 0 ? trackingImageSources(content.html, true) : htmlTrackers,
    [images.length, content.html, htmlTrackers]);
  useEffect(() => {
    if (!imagesOn) { imageRequest.current++; setStatus("blocked"); setImages([]); return; }
    // Failed formatting recovery still shows the cached text, so known gallery
    // metadata may load beside it.
    const settled = contentStatus === "ready" || (contentStatus === "error" && !!knownImages);
    if (!settled || noImages || (!needsGallery && !knownImages)) return;
    void show();
  }, [imagesOn, contentStatus, noImages, needsGallery, knownImages]);
  const isTracker = (image: MailImage) => image.likelyTracking || galleryTrackers.has(image.src) || likelyTrackingImage(image.src);
  const gallery = (inlineTrackers?: ReadonlySet<string>) => imagesOn && status === "shown" && images.map((image, index) =>
    !inlineTrackers?.has(image.src) && (!isTracker(image) || trackersRevealed) &&
      <ReaderImage key={image.src} mailId={mail.id} image={image} index={index} />);
  const hasTrackers = (body && htmlTrackers.size > 0) || (needsGallery && images.some(isTracker));
  const textBody = <MessageText text={mail.body || "This email has no plain-text body."} />;
  return <section className="message-images" aria-label="Email content">
    {body && mail.bodyUnavailable && <Notice text="Message body could not be parsed within the import limit. Downloadable attachment metadata is shown separately." />}
    {body && contentStatus === "loading" && <p role="status">Loading formatted email…</p>}
    {body && contentStatus === "error" && <><Notice text="Formatted email is unavailable. The text is shown instead." /><button type="button" className="link" onClick={() => void recoverContent()}>Retry formatted email</button></>}
    {body && !!content.attachments?.length && <Attachments api={api} mailId={mail.id} files={content.attachments} />}
    <div id={region}>
      {imagesOn && hasTrackers && <div className="image-retry">
        <span role="status">{trackersRevealed ? "Likely tracking images shown." :
          "Likely tracking images blocked. Loading them can tell the sender you opened this email."}</span>
        {canRevealTrackers && <button type="button" className="button" onClick={() => setRevealTrackers(value => !value)}>
          {trackersRevealed ? "Hide tracking images" : "Show blocked images"}
        </button>}
      </div>}
      {/* Images load on their own, so a failure is a quiet status, not an alert. */}
      {imagesOn && status === "error" && <p className="image-retry" role="status">
        Images could not be loaded. The email may be unavailable or archived.
        <button type="button" className="link" onClick={() => void show()}>Try images again</button>
      </p>}
      {body && <div className={paper ? "message-body paper" : "message-body"}>
        {content.html ? <FormattedMail mailId={mail.id} attachments={content.attachments} html={content.html} showImages={imagesOn} privacy={privacy} privateNames={names}
          trackingImages={htmlTrackers} revealTrackingImages={trackersRevealed}
          renderText={(text, segments) => <Redact text={text} segments={segments} />} redactText={(text) => redactPrivateText(text, names)}
          fallback={inlineTrackers => <>{textBody}{gallery(inlineTrackers)}</>} /> : textBody}
      </div>}
      {(!body || !content.html) && gallery()}
    </div>
  </section>;
}
