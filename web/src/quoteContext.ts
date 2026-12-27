// Match canonical Unicode equivalents, then slice the original string.
// Never guess between repeated or overlapping occurrences.
export function quoteContext(text:string,quote:string){
  if(!text||!quote||text===quote)return;
  const normalized=text.normalize("NFC");
  const needle=quote.normalize("NFC");
  const start=normalized.indexOf(needle);
  if(start<0||start!==normalized.lastIndexOf(needle))return;
  const end=start+needle.length;
  let left=start,right=end;
  if(text!==normalized){
    if(!Intl.Segmenter)return;
    const offsets=new Map<number,number>([[0,0]]);
    let at=0;
    for(const {index,segment} of new Intl.Segmenter(undefined,{granularity:"grapheme"}).segment(text)){
      at+=segment.normalize("NFC").length;
      offsets.set(at,index+segment.length);
    }
    left=offsets.get(start)??-1;
    right=offsets.get(end)??-1;
    if(left<0||right<0)return;
  }
  return [text.slice(0,left),text.slice(left,right),text.slice(right)];
}
