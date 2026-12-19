import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import rehypeHighlight from 'rehype-highlight';

export default function Markdown({text}:{text:string}) {
  return <ReactMarkdown remarkPlugins={[remarkGfm]} rehypePlugins={[rehypeHighlight]}
    components={{img:({alt})=><span>[Image: {alt||'omitted'}]</span>}}>
    {text}
  </ReactMarkdown>;
}
